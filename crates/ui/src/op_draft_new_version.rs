//! A new version of the part, or another drawing, under a page with a place that
//! is not applied: the place stays where its outline did not change, and it is
//! never replaced without a word where it did.
//! Gate map: covers ui::op_draft, app::commands::turn_places.
//! Provenance: our own page law. The plate is 60 x 30 mm and the tool 6 mm, so a
//! start at X30 Y0 goes down at X33 Y0.

use camcraft_app::commands::turn_places::{Lost, VERSION};
use camcraft_app::commands::{ImportDxf, MoveChainsToLayer, UpdateModel};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::operation::{OpParams, OpType, SrcRef};
use camcraft_app::path_picks::PathPick;
use camcraft_app::{model, posting, sketch};

use super::open;
use super::turn_doors::{milled, plunges};
use super::turn_source::{bench, ends, put};
use crate::state::{CommandKind, State};

fn block(lo: [f64; 3], hi: [f64; 3]) -> Vec<camcraft_app::geometry::Triangle> {
    cube(Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2])).facets.to_vec()
}

fn picked(st: &mut State) {
    open(st, "Cut");
    st.op_ui.params.path_picks_mut().unwrap().start = vec![PathPick::xy(Point2::new(30.0, 0.0))];
    st.drain_actions();
}

fn notes(st: &State) -> Vec<String> {
    model::operation_meta_of(&st.world, &model::find_by_name(&st.world, "Cut").unwrap()).needs_review
}

fn post(st: &mut State) -> Result<Vec<(f64, f64)>, String> {
    st.generate_operation("Cut");
    st.settle();
    posting::post_setup_unwritten(&st.world).map(|p| plunges(&p.program)).map_err(|e| e.to_string())
}

fn at(all: &[(f64, f64)], x: f64, y: f64) -> bool {
    all.iter().any(|p| (p.0 - x).hypot(p.1 - y) < 0.002)
}

/// A pad of 4 mm under the middle of the bottom face changes nothing at the start.
/// A plate that ends at X28 does: the start goes, and the post waits.
#[test]
fn a_new_version_keeps_a_start_where_nothing_changed() {
    let plate = |x: f64| block([-30.0, -15.0, -5.0], [x, 15.0, 2.0]);
    for (mesh, stays) in [([plate(30.0), block([-2.0, -2.0, -7.0], [2.0, 2.0, -5.0])].concat(), true), (plate(28.0), false)] {
        for hidden in [false, true] {
            let mut st = milled(OpType::Contour);
            let version = UpdateModel::new(&st.world, "Plate", Mesh::from_facets(mesh.clone())).unwrap();
            picked(&mut st);
            st.execute_edit(version);
            if !hidden {
                st.sync_ops_ui();
            }
            st.drain_actions();
            assert_eq!(st.op_ui.params.path_picks().start.len(), usize::from(stays), "{}", *st.status);
            assert_eq!(st.status.contains("could not follow"), !stays, "{}", *st.status);
            let posted = post(&mut st);
            if stays {
                assert!(notes(&st).is_empty(), "{:?}", notes(&st));
                assert!(at(posted.as_ref().unwrap(), 33.0, 0.0), "{posted:?}");
            } else {
                assert_eq!(notes(&st), [Lost::NOTES[1]]);
                assert!(posted.is_err(), "{posted:?}");
            }
        }
    }
}

/// The hole list has a stored note already (#8811). The hole that was taken off
/// is not back while the list is right, and it never posts without a look.
#[test]
fn a_new_version_of_a_plate_with_holes_brings_no_hole_back() {
    let mut st = super::turn_doors::drill([(-15.0, -3.0), (15.0, 3.0)]);
    open(&mut st, "Cut");
    let OpParams::Drill { holes, .. } = &mut st.op_ui.params else { panic!("a drill") };
    holes.remove(0);
    st.drain_actions();
    let e = model::find_by_name(&st.world, "Plate").unwrap();
    let mut facets = model::facets_of(&st.world, &e).unwrap().to_vec();
    facets.extend(block([-2.0, -2.0, -7.0], [2.0, 2.0, -5.0]));
    st.execute_edit(UpdateModel::new(&st.world, "Plate", Mesh::from_facets(facets)).unwrap());
    st.drain_actions();
    let OpParams::Drill { holes, .. } = &st.op_ui.params else { panic!("a drill") };
    assert_eq!(holes.len(), 1, "{}", *st.status);
    assert!(post(&mut st).is_err());
    assert_eq!(notes(&st), [VERSION]);
}

/// The Source is a whole drawing with two outlines. The other outline goes to a
/// layer, by the tool of an agent or a command: the start stays and is posted.
#[test]
fn a_layer_of_another_outline_keeps_the_start() {
    let square = |y: i32| format!("0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n10\n-30\n20\n{}\n10\n30\n20\n{}\n10\n30\n20\n{}\n10\n-30\n20\n{}\n", y - 15, y - 15, y + 15, y + 15);
    let dxf = format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{}{}0\nENDSEC\n0\nEOF\n", square(0), square(60));
    let mut st = milled(OpType::Contour);
    st.execute_edit(ImportDxf::from_bytes(&st.world, Some("Setup1"), "P.dxf", dxf.as_bytes(), &Default::default()).unwrap());
    open(&mut st, "Cut");
    st.op_ui.set_src(&SrcRef::Entity("P".into()));
    st.apply_operation_params("Cut");
    st.drain_actions();
    st.sync_ops_ui();
    picked(&mut st);
    let id = sketch::find(&st.world, "P").unwrap().1.data.chains().closed[1].id;
    let layer = MoveChainsToLayer::new(&st.world, "P", &[id], "marks").unwrap();
    st.execute_edit(layer);
    st.drain_actions();
    assert_eq!(st.op_ui.params.path_picks().start.len(), 1, "{}", *st.status);
    let posted = post(&mut st);
    assert!(at(posted.as_ref().unwrap(), 33.0, 0.0), "{posted:?} {:?}", notes(&st));
}

/// A place that went is an edit of the page: each way to a program goes past it.
/// Discard is the user's own word for the stored places. The slot is from X5 to
/// X20, and its end on the page is X25 when the plate gets shorter. The stored
/// ends have the note of a new version (#8811), as before.
#[test]
fn a_lost_place_makes_the_post_wait_until_the_user_says_so() {
    let dropped = |st: &State| notes(st).iter().any(|n| n == Lost::NOTES[4]);
    for way in ["generate", "apply", "leave", "discard"] {
        let mut st = bench("Plate");
        put(&mut st.op_ui.params, [5.0, 0.0, 25.0, 0.0]);
        st.drain_actions();
        let version = UpdateModel::new(&st.world, "Plate", Mesh::from_facets(block([-30.0, -15.0, -5.0], [28.0, 15.0, 2.0]))).unwrap();
        st.execute_edit(version);
        st.drain_actions();
        st.sync_ops_ui();
        assert!(st.has_page_edits() && st.status.contains("could not follow"), "{}", *st.status);
        assert_eq!(ends(&st.op_ui.params), [5.0, 0.0, 20.0, 0.0]);
        match way {
            "generate" => {}
            "apply" => st.apply_operation_params("Cut"),
            "leave" => crate::actions::target(&mut st, crate::state::UiTarget::SetupNode("Setup1".into(), crate::state::SetupPage::Settings)),
            _ => st.discard_page_edits(),
        }
        st.drain_actions();
        st.sync_ops_ui();
        st.drain_actions();
        let posted = post(&mut st);
        assert!(notes(&st).contains(&VERSION.to_owned()) && posted.is_err(), "{way}: {posted:?}");
        assert_eq!(dropped(&st), way != "discard", "{way}: {:?}", notes(&st));
        if way == "discard" {
            continue;
        }
        assert!(posted.as_ref().is_err_and(|e| e.contains("were dropped")), "{way}: {posted:?}");
        if way == "apply" {
            // Back over the generation and the note, and the note again.
            for (step, waits) in [(CommandKind::Undo, true), (CommandKind::Undo, false), (CommandKind::Redo, true)] {
                st.run(step);
                assert_eq!(dropped(&st), waits);
            }
            st.sync_ops_ui();
        }
        if way == "leave" {
            // The user looked at the stored ends.
            let word = camcraft_app::commands::MarkOperationReviewed::new(&st.world, "Cut").unwrap();
            st.execute_edit(word);
            let posted = post(&mut st);
            assert!(posted.is_ok(), "{posted:?} {:?}", notes(&st));
            continue;
        }
        // New ends are the answer to the lost ones.
        open(&mut st, "Cut");
        put(&mut st.op_ui.params, [5.0, 0.0, 22.0, 0.0]);
        st.apply_operation_params("Cut");
        st.drain_actions();
        assert_eq!(notes(&st), [VERSION], "{way}");
    }
}

/// Only a start answers a lost start: an exit does not, on the page before Apply
/// or after it.
#[test]
fn an_exit_is_no_answer_to_a_lost_start() {
    for applied in [false, true] {
        let mut st = milled(OpType::Contour);
        picked(&mut st);
        let version = UpdateModel::new(&st.world, "Plate", Mesh::from_facets(block([-30.0, -15.0, -5.0], [28.0, 15.0, 2.0]))).unwrap();
        st.execute_edit(version);
        st.drain_actions();
        st.sync_ops_ui();
        let apply = |st: &mut State| {
            st.apply_operation_params("Cut");
            st.drain_actions();
            st.sync_ops_ui();
        };
        if applied {
            apply(&mut st);
        }
        st.op_ui.params.path_picks_mut().unwrap().exit = vec![PathPick::xy(Point2::new(-30.0, 0.0))];
        apply(&mut st);
        assert_eq!(notes(&st), [Lost::NOTES[1]], "applied {applied}");
        st.op_ui.params.path_picks_mut().unwrap().start = vec![PathPick::xy(Point2::new(28.0, 0.0))];
        apply(&mut st);
        assert!(notes(&st).is_empty(), "applied {applied}: {:?}", notes(&st));
    }
}

/// A new version of plate A under a list that is not applied: with the hole of
/// the list, and with that hole at another place.
#[test]
fn a_new_version_without_the_hole_of_the_page_waits() {
    use super::new_source::{A, edit, frames, job, note, places, plate, post};
    for (holes, stays) in [([(-10.0, 0.0), (15.0, 3.0)], true), ([(-15.0, -3.0), (10.0, 0.0)], false)] {
        let mut st = job(OpType::Drill, plate(A, (0.0, 40.0)));
        edit(OpType::Drill, &mut st.op_ui.params);
        let version = UpdateModel::new(&st.world, "A", plate(holes, (0.0, 0.0))).unwrap();
        st.execute_edit(version);
        frames(&mut st, 1);
        st.apply_operation_params("Cut");
        frames(&mut st, 1);
        assert_eq!(note(&st).iter().any(|n| n == Lost::NOTES[0]), !stays, "{holes:?}: {:?}", note(&st));
        if stays {
            assert_eq!(places(&super::live(&st, "Cut").params), [(15.0, 3.0)]);
        } else {
            assert!(post(&mut st).starts_with("STOP"));
        }
    }
}

/// Another depth of a stored hole is no new pick of the lost holes, on the page before
/// Apply or after it. Another list of holes is one.
#[test]
fn a_depth_is_no_answer_to_lost_holes() {
    use super::new_source::{A, edit, frames, job, note, plate};
    for first in ["the loss", "a depth"] {
        let mut st = job(OpType::Drill, plate(A, (0.0, 40.0)));
        edit(OpType::Drill, &mut st.op_ui.params);
        st.execute_edit(UpdateModel::new(&st.world, "A", plate([(-15.0, -3.0), (10.0, 0.0)], (0.0, 0.0))).unwrap());
        let lost = |st: &State| note(st).iter().any(|n| n == Lost::NOTES[0]);
        for (step, waits) in [(first, true), ("a depth", true), ("a hole less", false)] {
            frames(&mut st, 1);
            let OpParams::Drill { holes, .. } = &mut st.op_ui.params else { panic!("a drill") };
            match step {
                "a depth" => holes[0].floor_z += 1.0,
                "a hole less" => drop(holes.remove(1)),
                _ => {}
            }
            st.apply_operation_params("Cut");
            frames(&mut st, 1);
            assert_eq!(lost(&st), waits, "{first}, {step}: {:?}", note(&st));
        }
    }
}
