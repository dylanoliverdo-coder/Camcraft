//! #6383: the Threading op's edit-time pitch-fit predicate. One arm, one pin:
//! each guard of `thread_insert_too_wide` has a case that goes red when the
//! guard is flipped. The kernel's own door is pinned in camcraft-motion's
//! `turning_thread_guards`; this file is the app-level reading of a tool.
//!
//! Gate map (M4.4): covers camcraft_app::operation (thread_fit).
//! Lane shape (M4.4): all tests here run in seconds.
//! Provenance: our own fixtures over the shipped catalog; no vendor material.

use camcraft_app::operation::thread_insert_too_wide;
use camcraft_app::tools::{catalog, Tool, ToolKind};

fn insert(width: f64) -> Tool {
    let mut t = catalog().into_iter().find(|(n, _)| *n == "TD-1732-60").map(|(_, t)| t).expect("catalog insert");
    t.width = width;
    t
}

#[test]
fn an_insert_wider_than_the_pitch_is_too_wide_and_a_narrow_one_is_not() {
    assert!(thread_insert_too_wide(&insert(1.2), 1.0, 0.05), "1.2 insert on a 1.0 pitch");
    assert!(!thread_insert_too_wide(&insert(0.4), 1.0, 0.05), "a narrow insert shows nothing");
}

#[test]
fn the_edge_follows_the_tolerance_like_generate() {
    assert!(thread_insert_too_wide(&insert(0.91), 1.0, 0.05), "a width past pitch - 2 tol does not fit");
    assert!(!thread_insert_too_wide(&insert(0.89), 1.0, 0.05));
    assert!(!thread_insert_too_wide(&insert(0.91), 1.0, 0.0), "a zero tolerance leaves room");
}

#[test]
fn only_a_threading_insert_is_judged() {
    let mut other = insert(1.2);
    other.kind = ToolKind::Groove;
    assert!(!thread_insert_too_wide(&other, 1.0, 0.05), "the tool law owns a wrong kind");
}

#[test]
fn a_value_that_another_door_refuses_is_not_this_doors_word() {
    assert!(!thread_insert_too_wide(&insert(1.2), f64::NAN, 0.05));
    assert!(!thread_insert_too_wide(&insert(f64::NAN), 1.0, 0.05));
    assert!(!thread_insert_too_wide(&insert(1.2), 1.0, f64::INFINITY));
    // A pitch under twice the tolerance fits no width; a zero width is still "no width".
    assert!(thread_insert_too_wide(&insert(0.1), 0.05, 0.05), "the predicate says too wide");
    assert!(!thread_insert_too_wide(&insert(0.0), 0.05, 0.05), "no width");
    assert!(!thread_insert_too_wide(&insert(-0.1), 0.05, 0.05), "a negative width");
    assert!(!thread_insert_too_wide(&insert(1.2), 0.0, 0.05), "no pitch");
    assert!(!thread_insert_too_wide(&insert(1.2), -1.0, 0.05), "a negative pitch");
    assert!(!thread_insert_too_wide(&insert(1.2), 1.0, -0.1), "a negative tolerance");
}
