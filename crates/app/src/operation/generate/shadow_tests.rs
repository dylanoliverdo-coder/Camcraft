//! #8351: main's held post, kept on the head's path.

use super::*;
use crate::cl::MoveKind;

fn p(z: f64, r: f64) -> Point3 {
    Point3::new(r, 0.0, z)
}

fn mv(kind: MoveKind, from: Point3, to: Point3) -> crate::cl::Move {
    crate::cl::Move { rotary: None, kind, from, to, feed: (kind != MoveKind::Rapid).then_some(100.0), arc: None, axis: None }
}

fn path(moves: Vec<crate::cl::Move>) -> Toolpath {
    Toolpath { moves, ..Toolpath::default() }
}

/// Main's walk: an approach, a ride up, then the radial retract at Z 40 out through the ring (move 2).
fn main_walk() -> Toolpath {
    path(vec![
        mv(MoveKind::Rapid, p(48.0, 10.85), p(-16.0, 10.85)),
        mv(MoveKind::Feed, p(-16.0, 10.85), p(40.0, 8.8)),
        mv(MoveKind::Rapid, p(40.0, 8.8), p(40.0, 10.85)),
    ])
}

/// The head's walk: an axial rapid at r 10.85 (move 0) passing the retract's outer end, the radial
/// rapid in at Z 40 (move 1), the ride down, the axial retract (move 3).
fn head_walk() -> Toolpath {
    path(vec![
        mv(MoveKind::Rapid, p(48.0, 10.85), p(40.0, 10.85)),
        mv(MoveKind::Rapid, p(40.0, 10.85), p(40.0, 8.8)),
        mv(MoveKind::Feed, p(40.0, 8.8), p(-16.0, 10.85)),
        mv(MoveKind::Rapid, p(-16.0, 10.85), p(48.0, 10.85)),
    ])
}

#[test]
fn main_s_rapid_in_stock_lands_on_the_head_s_rapid_that_retraces_it() {
    let mut warns = Vec::new();
    let main = vec![Warning::RapidInStock { at: 2 }, Warning::RapidInStock { at: 2 }];
    let mut head = head_walk();
    held_as_main(OpType::TaperTurning, &mut head, &mut warns, &main_walk(), main).expect("held, not refused");
    // Move 3 runs through the retract's outer end too, but only move 1 covers all of it.
    assert_eq!(warns, vec![Warning::RapidInStock { at: 1 }]);
    // The note says whose verdict it is and names main's own rapid, not the head's clear move as one in stock.
    let note = kept_note(&head, 1).expect("main's rapid named");
    assert_eq!(head.notes, vec![note.to_owned()]);
    for text in [MAIN_KEPT, "Held for safety: rapid move 1 holds the post, because the same ride cut away from the chuck rapids through stock", "exit rapid, move 2 (Z 40.000 r 8.800 -> Z 40.000 r 10.850, mm) travels through stock", "none of this path's own rapids is in stock", "Set a start or exit pick in air, or clear that stock with an earlier operation"] {
        assert!(note.contains(text), "{text}: {note}");
    }
    assert!(kept_note(&head, 3).is_none() && kept_note(&head, 0).is_none());
}

#[test]
fn a_head_with_an_advisory_still_takes_main_s_rapid_in_stock() {
    // Only a warning that holds the post makes the head's own verdict stand.
    let mut warns = vec![Warning::GrooveThreadPattern { at: 0 }];
    let mut head = head_walk();
    held_as_main(OpType::TaperTurning, &mut head, &mut warns, &main_walk(), vec![Warning::RapidInStock { at: 2 }]).expect("held, not refused");
    assert_eq!(warns, vec![Warning::GrooveThreadPattern { at: 0 }, Warning::RapidInStock { at: 1 }]);
    assert!(kept_note(&head, 1).is_some(), "{:?}", head.notes);
}

/// An axial rapid (move 0), a ride, then a short rapid on move 0's own line (move 2).
fn on_line() -> Vec<crate::cl::Move> {
    vec![
        mv(MoveKind::Rapid, p(48.0, 10.85), p(-16.0, 10.85)),
        mv(MoveKind::Feed, p(-16.0, 10.85), p(40.0, 10.85)),
        mv(MoveKind::Rapid, p(40.0, 10.85), p(20.0, 10.85)),
    ]
}

#[test]
fn every_convicted_rapid_is_named_when_one_lies_on_another_s_line() {
    // Pre-review r4, NIT 1: the same path on both sides; main convicts moves 0 and 2, and move 2 lies on
    // move 0's line. Each keeps its own index.
    let (main, mut head) = (path(on_line()), path(on_line()));
    let mut warns = Vec::new();
    held_as_main(OpType::ProfileFinish, &mut head, &mut warns, &main, vec![Warning::RapidInStock { at: 0 }, Warning::RapidInStock { at: 2 }]).expect("held");
    assert_eq!(warns, vec![Warning::RapidInStock { at: 0 }, Warning::RapidInStock { at: 2 }]);
    assert!(kept_note(&head, 0).is_some_and(|n| n.contains("opening rapid, move 0")) && kept_note(&head, 2).is_some_and(|n| n.contains("exit rapid, move 2")), "{:?}", head.notes);
    // A rapid the path makes twice (moves 2 and 4, the same line): each convicted one keeps its own index.
    let mut twice = on_line();
    twice.extend([mv(MoveKind::Feed, p(20.0, 10.85), p(40.0, 10.85)), mv(MoveKind::Rapid, p(40.0, 10.85), p(20.0, 10.85))]);
    let (main2, mut head2, mut warns2) = (path(twice.clone()), path(twice), Vec::new());
    held_as_main(OpType::ProfileFinish, &mut head2, &mut warns2, &main2, vec![Warning::RapidInStock { at: 2 }, Warning::RapidInStock { at: 4 }]).expect("held");
    assert_eq!(warns2, vec![Warning::RapidInStock { at: 2 }, Warning::RapidInStock { at: 4 }]);
    // Shifted by one move, the two rapids tie at distance 0 for main's move 2: the shorter one stands.
    let mut moves = vec![mv(MoveKind::Feed, p(60.0, 10.85), p(48.0, 10.85))];
    moves.extend(on_line());
    assert_eq!(nearest_rapid(&path(moves), &main, 2), 3);
}

#[test]
fn a_head_already_held_takes_nothing_of_main_s() {
    let mut warns = vec![Warning::Gouge { at: 2 }];
    held_as_main(OpType::TaperTurning, &mut head_walk(), &mut warns, &main_walk(), vec![Warning::RapidInStock { at: 2 }]).expect("held");
    assert_eq!(warns, vec![Warning::Gouge { at: 2 }]);
}

#[test]
fn main_s_other_held_kind_refuses_the_head_by_name() {
    let mut warns = Vec::new();
    let e = held_as_main(OpType::TaperTurning, &mut head_walk(), &mut warns, &main_walk(), vec![Warning::Gouge { at: 1 }]).expect_err("main holds the post");
    let text = e.to_string();
    assert!(text.contains("the same ride walked away from the chuck is held") && text.contains(&Warning::Gouge { at: 1 }.to_string()), "{text}");
}

#[test]
fn main_s_advisory_holds_nothing() {
    let mut warns = Vec::new();
    held_as_main(OpType::TaperTurning, &mut head_walk(), &mut warns, &main_walk(), vec![Warning::GrooveThreadPattern { at: 1 }]).expect("posts");
    assert!(warns.is_empty(), "{warns:?}");
}

#[test]
fn main_s_opening_rapid_is_the_head_s_opening_rapid() {
    let mut warns = Vec::new();
    held_as_main(OpType::TaperTurning, &mut head_walk(), &mut warns, &main_walk(), vec![Warning::RapidInStock { at: 0 }]).expect("held");
    // Move 3 retraces main's approach exactly; the head's own opening rapid takes its place.
    assert_eq!(warns, vec![Warning::RapidInStock { at: 0 }]);
}
