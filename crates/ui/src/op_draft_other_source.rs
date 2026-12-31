//! The stored Source changes under a page with places that are not applied: an
//! agent gives another one, or an Undo brings the one before back. The places of
//! the page land only where they lie on the Source that is stored then.
//! Gate map: covers ui::op_draft, ui::hole_pick, app::commands::operation.
//! Provenance: our own page law. The hole centres are by hand.

use camcraft_app::commands::EditOperationLinks;
use camcraft_app::commands::turn_places::Lost;
use camcraft_app::operation::{self, OpParams, OpType, SrcRef};

use super::live;
use super::new_source::{frames, job, note, places, plate, post};
use super::turn_doors::agent;
use super::two_bodies::{XY, at, edges, go, lay, pick, posted, queued, two};
use crate::state::{CommandKind, State};

const HOLES: [XY; 2] = [(-15.0, -3.0), (15.0, 3.0)];

/// The page of a Drill on plate A without the left hole. Plate B has the same
/// holes 40 mm on in Y.
fn without_the_left_hole(st: &mut State) {
    let OpParams::Drill { holes, .. } = &mut st.op_ui.params else { panic!("a drill") };
    holes.retain(|h| h.xy.x > 0.0);
    st.drain_actions();
}

/// The Source is the stock with two plates in it, chosen on the page or applied.
/// Plate A makes a half turn: the hole that was taken off is not drilled.
#[test]
fn a_drill_on_a_stock_with_two_plates_follows_or_waits() {
    for applied in [false, true] {
        let mut st = job(OpType::Drill, plate(HOLES, (0.0, 40.0)));
        st.op_ui.set_src(&SrcRef::Stock);
        frames(&mut st, 1);
        if applied {
            st.apply_operation_params("Cut");
            frames(&mut st, 1);
        }
        without_the_left_hole(&mut st);
        frames(&mut st, 1);
        go(&mut st, "A", lay((0.0, 0.0), 2));
        frames(&mut st, 1);
        st.apply_operation_params("Cut");
        frames(&mut st, 1);
        let nc = post(&mut st);
        assert!(nc == "POST [(-15.0, -3.0)]" || (applied && nc.starts_with("STOP")), "{applied}: {nc} {:?}", note(&st));
    }
}

/// The stored Source changed under a page with a list that is not applied. An
/// agent gives plate B and detects its holes; or the operation was on plate B, and
/// two Undos bring that back. The page's list is of plate A, so it does not land.
#[test]
fn a_list_of_the_source_before_does_not_land() {
    let b_holes = || HOLES.map(|(x, y)| (x, y + 40.0)).to_vec();
    let entity = |name: &str| SrcRef::Entity(name.into());
    let detect = |st: &mut State| agent(st, "detect_holes", serde_json::json!({ "name": "Cut" }));
    for job_two in [false, true] {
        for way in ["apply", "picked again", "first hole"] {
            let picked = way == "picked again";
            let mut st = job(OpType::Drill, plate(HOLES, (0.0, 40.0)));
            if job_two {
                let to = |st: &mut State, name: &str| {
                    st.execute_edit(EditOperationLinks::new(&st.world, "Cut", None, Some(entity(name))).unwrap());
                    frames(st, 1);
                    detect(st);
                    frames(st, 1);
                };
                to(&mut st, "B");
                to(&mut st, "A");
                without_the_left_hole(&mut st);
                queued(&mut st, CommandKind::Undo);
                queued(&mut st, CommandKind::Undo);
            } else {
                without_the_left_hole(&mut st);
                st.execute_edit(EditOperationLinks::new(&st.world, "Cut", None, Some(entity("B"))).unwrap());
                frames(&mut st, 1);
                detect(&mut st);
            }
            frames(&mut st, 1);
            let now = live(&st, "Cut");
            assert_eq!((now.src, places(&now.params)), (entity("B"), b_holes()), "{job_two}: {}", *st.status);
            assert!(note(&st).is_empty(), "{:?}", note(&st));
            if picked {
                // The user takes the list of plate B and its left hole off: it lands.
                st.op_ui.params = live(&st, "Cut").params;
                without_the_left_hole(&mut st);
            }
            if way == "first hole" {
                // Start, "Type X Y", and "Automatic" again: the list gets no new owner.
                for start in [vec![(15.0, 43.0)], Vec::new()] {
                    pick(&mut st, &start, &[]);
                    frames(&mut st, 1);
                }
            }
            st.apply_operation_params("Cut");
            frames(&mut st, 1);
            let nc = post(&mut st);
            if picked {
                assert_eq!((nc.as_str(), note(&st)), ("POST [(15.0, 43.0)]", Vec::new()), "{job_two}");
            } else {
                assert_eq!(places(&live(&st, "Cut").params), b_holes(), "{job_two}");
                assert!(nc.starts_with("STOP") && note(&st) == [Lost::NOTES[0]], "{job_two}: {nc} {:?}", note(&st));
            }
        }
    }
}

/// The same for a start point: another door gives the edges of "B" as the Source.
#[test]
fn a_start_of_the_source_before_does_not_land() {
    let mut st = two(OpType::Contour);
    pick(&mut st, &[(30.0, 5.0)], &[]);
    let src = edges(&st, &["B"], true);
    st.execute_edit(EditOperationLinks::new(&st.world, "Cut", None, Some(src)).unwrap());
    frames(&mut st, 1);
    let nc = posted(&mut st);
    assert!(nc.is_err() && note(&st) == [Lost::NOTES[1]], "{nc:?} {:?}", note(&st));
    pick(&mut st, &[(30.0, 85.0)], &[]);
    let nc = posted(&mut st);
    assert!(at(&nc, (33.0, 85.0)) && note(&st).is_empty(), "{nc:?} {:?}", note(&st));
}

/// The start is on the path of the cutter round "Plate", 3 mm beside it. Another
/// door makes the Source smaller, to the edges of "Plate": the start lies on it.
#[test]
fn a_start_beside_the_edge_lies_on_a_smaller_source() {
    let mut st = two(OpType::Contour);
    pick(&mut st, &[(33.0, 5.0)], &[]);
    let src = edges(&st, &["Plate"], true);
    st.execute_edit(EditOperationLinks::new(&st.world, "Cut", None, Some(src)).unwrap());
    frames(&mut st, 1);
    let nc = posted(&mut st);
    assert!(at(&nc, (33.0, 5.0)) && note(&st).is_empty(), "{nc:?} {:?}", note(&st));
}

/// Only a first hole is picked on the page. Another door gives plate B with its
/// holes, and then plate A again: the list is the stored one, never the one of
/// plate B under plate A.
#[test]
fn a_list_that_nobody_touched_is_the_stored_one() {
    let entity = |name: &str| SrcRef::Entity(name.into());
    for n in [0, 1] {
        let mut st = job(OpType::Drill, plate(HOLES, (0.0, 40.0)));
        pick(&mut st, &[(15.0, 3.0)], &[]);
        for name in ["B", "A"] {
            frames(&mut st, n);
            let mut params = live(&st, "Cut").params;
            let OpParams::Drill { holes, .. } = &mut params else { panic!("a drill") };
            *holes = operation::holes_of(&st.world, Some("Setup1"), &entity(name)).unwrap();
            st.execute_edit(camcraft_app::commands::EditOperationParams::with_source(&st.world, "Cut", params, entity(name)).unwrap());
            frames(&mut st, n);
        }
        st.apply_operation_params("Cut");
        frames(&mut st, 1);
        let mut list = places(&live(&st, "Cut").params);
        list.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!((list, live(&st, "Cut").src), (HOLES.to_vec(), entity("A")), "{n}: {}", *st.status);
    }
}

/// Random changes of the stored Source by another door, with the holes of that
/// plate, and Undo; a hole that is taken off on the page, and a first hole that is
/// picked and set back to automatic. What is posted is in the plate of the stored
/// Source, or nothing is posted.
#[test]
fn chains_of_stored_sources_under_a_page() {
    let entity = |name: &str| SrcRef::Entity(name.into());
    let (mut posts, mut stops) = (0, 0);
    for seed in 1..60_u32 {
        let mut x = seed.wrapping_mul(0x9e37_79b9);
        let mut roll = |n: u32| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x % n
        };
        let mut st = job(OpType::Drill, plate(HOLES, (0.0, 40.0)));
        let (mut said, mut steps) = (Vec::new(), 0);
        for _ in 0..8 {
            let on_b = live(&st, "Cut").src == entity("B");
            match roll(5) {
                0 => {
                    let name = if on_b { "A" } else { "B" };
                    let mut params = live(&st, "Cut").params;
                    let OpParams::Drill { holes, .. } = &mut params else { panic!("a drill") };
                    *holes = operation::holes_of(&st.world, Some("Setup1"), &entity(name)).unwrap();
                    st.execute_edit(camcraft_app::commands::EditOperationParams::with_source(&st.world, "Cut", params, entity(name)).unwrap());
                    steps += 1;
                    said.push(name);
                }
                1 if steps > 0 => {
                    queued(&mut st, CommandKind::Undo);
                    steps -= 1;
                    said.push("undo");
                }
                2 => {
                    let OpParams::Drill { holes, .. } = &mut st.op_ui.params else { panic!("a drill") };
                    if holes.len() > 1 {
                        holes.remove(roll(2) as usize);
                        said.push("a hole less");
                    }
                }
                3 => {
                    pick(&mut st, &[(15.0, if on_b { 43.0 } else { 3.0 })], &[]);
                    said.push("first hole");
                }
                4 => {
                    pick(&mut st, &[], &[]);
                    said.push("automatic");
                }
                _ => continue,
            }
            let n = roll(3) as usize;
            frames(&mut st, n);
        }
        st.apply_operation_params("Cut");
        frames(&mut st, 1);
        let on_b = live(&st, "Cut").src == entity("B");
        let list = places(&live(&st, "Cut").params);
        assert!(list.iter().all(|p| (p.1 > 20.0) == on_b), "seed {seed} {said:?}: {list:?} {on_b} {}", *st.status);
        if post(&mut st).starts_with("POST") { posts += 1 } else { stops += 1 }
    }
    assert!(posts > 5 && stops > 2, "{posts} {stops}");
}

/// A hole pick and a detected list wait in the queue behind an Undo that brings
/// the other Source back: neither lands on it.
#[test]
fn a_queued_pick_of_the_source_before_does_not_land() {
    let entity = |name: &str| SrcRef::Entity(name.into());
    for detected in [false, true] {
        let mut st = job(OpType::Drill, plate(HOLES, (0.0, 40.0)));
        for name in ["B", "A"] {
            let mut params = live(&st, "Cut").params;
            let OpParams::Drill { holes, .. } = &mut params else { panic!("a drill") };
            *holes = operation::holes_of(&st.world, Some("Setup1"), &entity(name)).unwrap();
            st.execute_edit(camcraft_app::commands::EditOperationParams::with_source(&st.world, "Cut", params, entity(name)).unwrap());
            frames(&mut st, 1);
        }
        st.pending.push_back(CommandKind::Undo);
        if detected {
            st.detect_holes("Cut");
        } else {
            crate::hole_pick::remove_at(&mut st, "Cut", 0);
        }
        frames(&mut st, 2);
        let now = live(&st, "Cut");
        assert!(now.src == entity("B") && places(&now.params).iter().all(|p| p.1 > 20.0), "{detected}: {:?} {}", places(&now.params), *st.status);
        assert!(detected || post(&mut st).starts_with("STOP"), "{:?}", note(&st));
    }
}
