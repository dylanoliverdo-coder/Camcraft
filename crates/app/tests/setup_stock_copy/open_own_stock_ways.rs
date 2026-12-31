//! #9328: the jobs beside the table of `open_own_stock`: what still posts, the
//! ways out, a saved project, and the stocks that a program goes through.
//!
//! Provenance: our own synthetic meshes; no vendor material.
//!
//! Gate map (#9328): covers app::setup_stock_open, app::pick (winding),
//! app::posting, app::stock_sim (route).

use super::*;

fn body(x0: f64, x1: f64) -> Vec<Triangle> {
    cube(Point3::new(x0, -40.0, 0.0), Point3::new(x1, 40.0, 12.0)).facets.to_vec()
}

/// The job is right on a full block, so only the mesh can hold it.
#[test]
fn a_closed_stock_posts_and_an_open_one_does_not() {
    for (what, facets, is_open) in [
        ("a closed block", closed(), false),
        ("a neighbour two times, no gap", [closed(), strip(-20.0, 10.0).to_vec()].concat(), false),
        ("two bodies that share a face", [body(-40.0, 0.0), body(0.0, 40.0)].concat(), false),
        ("two bodies that overlap", [body(-40.0, 10.0), body(0.0, 40.0)].concat(), false),
        ("no top at X10..40", open(), true),
        ("no top at X10..40, a neighbour two times", open_twice(), true),
    ] {
        let j = Job::new(facets, 1).right();
        let (posted, lines) = (j.post(), named(&j.world));
        assert_eq!(posted.is_err(), is_open, "{what}: {posted:?}");
        assert_eq!(lines.len(), usize::from(is_open), "{what}: {lines:?}");
        if is_open {
            assert!(lines[0].contains("setup 'Setup1'") && lines[0].contains("'blank'") && lines[0].contains("Z12.000"), "{what}: {lines:?}");
        }
    }
}

/// A document without setups has one stock, and the simulation cuts it too.
#[test]
fn a_document_without_setups_is_read() {
    for (facets, is_open) in [(closed(), false), (open(), true)] {
        let j = Job::new(facets, 0).right();
        assert!(camcraft_app::setup::names(&j.world).is_empty());
        let (posted, lines) = (j.post(), named(&j.world));
        assert_eq!(posted.is_err(), is_open, "{posted:?}");
        assert_eq!(lines.len(), usize::from(is_open), "{lines:?}");
        assert!(lines.iter().all(|l| l.contains("the stock is a model") && l.contains("'blank'")), "{lines:?}");
    }
}

/// The same right job with a gap at each other place, or with a slit wider than
/// the limit of 0.001 mm. A T-vertex on an edge of the top is no gap.
#[test]
fn a_gap_at_each_place_of_the_stock_holds_the_post() {
    let without = |on: fn(&Point3) -> bool| -> Vec<Triangle> {
        closed().into_iter().filter(|f| ![f.a, f.b, f.c].iter().all(on)).collect()
    };
    for (what, facets, is_open) in [
        ("a side", without(|p| p.x > 39.0), true),
        ("the bottom", without(|p| p.z < 1.0), true),
        ("a slit of 0.002 mm in the top", blank(&[strip(-40.0, 5.0), strip(5.002, 40.0)]), true),
        ("a T-vertex on two edges of the top", blank(&[strip(-40.0, 5.0), strip(5.0, 40.0)]), false),
    ] {
        let j = Job::new(facets, 1).right();
        let (posted, lines) = (j.post(), named(&j.world));
        assert_eq!(posted.is_err(), is_open, "{what}: {posted:?}");
        assert_eq!(lines.len(), usize::from(is_open), "{what}: {lines:?}");
    }
}

/// The verdict stays in a saved project, and a box as the stock is a way out.
#[test]
fn a_saved_project_keeps_the_hold_and_a_box_ends_it() {
    let mut j = Job::new(open(), 1).right();
    let lines = named(&j.world);
    assert_eq!(lines.len(), 1, "{lines:?}");

    let saved = camcraft_app::project::save_text(&j.world).expect("save");
    let reopened = new_world();
    camcraft_app::project::open(&reopened, &saved).expect("open");
    assert_eq!(named(&reopened), lines);
    assert!(posting::post_setup_unwritten(&reopened).is_err());

    set_stock(&j.world, &mut j.h, "Setup1", StockShape::Box { dx: 80.0, dy: 80.0, dz: 12.0 }, 0.0);
    j.h.execute(&j.world, RegenerateProgram::new(&j.world));
    assert_eq!(named(&j.world), Vec::<String>::new());
    let posted = j.post();
    assert!(posted.is_ok(), "{posted:?}");
    assert!(j.h.undo(&j.world) && j.h.undo(&j.world));
    assert_eq!(named(&j.world), lines, "undo");
}

/// Each stock that the simulation goes through is read one time. One that no
/// operation stands on, after the last setup of the program, is not read.
#[test]
fn each_stock_of_the_program_is_named_one_time() {
    let mut j = Job::new(open(), 3);
    assert_eq!(named(&j.world), Vec::<String>::new(), "no operation");

    face_from(&j.world, &mut j.h, "Setup2", "Face2", 11.0, 32.0);
    let lines = named(&j.world);
    assert!(lines.len() == 1 && lines[0].contains("'Setup2'"), "{lines:?}");

    face_from(&j.world, &mut j.h, "Setup1", "Face1", 11.5, 32.0);
    face_from(&j.world, &mut j.h, "Setup1", "Face1b", 11.2, 32.0);
    let lines = named(&j.world);
    assert_eq!(lines.len(), 2, "{lines:?}");

    // Setup3 takes what Setup2 leaves: it stands on the stock of Setup2. It still
    // declares the open model, and it is judged against that too (#9399).
    j.h.execute(&j.world, SetSetupStockSource::new(&j.world, "Setup3", StockSource::FromPrevious).expect("carry"));
    face_from(&j.world, &mut j.h, "Setup3", "Face3", 10.0, 32.0);
    let more = named(&j.world);
    assert_eq!(more.len(), 3, "{more:?}");
    assert!(more[..2] == lines[..] && more[2].contains("setup 'Setup3' declares"), "{more:?}");
}

/// Setup2 has the open stock and no operation. The stock of Setup1 is clipped
/// to it on the way into Setup3, so its gap takes material away there.
#[test]
fn an_open_stock_between_two_setups_is_named() {
    let mut j = Job::new(open(), 3);
    let block = |dz: f64| StockShape::Box { dx: 80.0, dy: 80.0, dz };
    set_stock(&j.world, &mut j.h, "Setup1", block(30.0), 0.0);
    set_stock(&j.world, &mut j.h, "Setup3", block(12.0), 0.0);
    face_from(&j.world, &mut j.h, "Setup1", "Face1", 28.0, 40.0);
    assert_eq!(named(&j.world), Vec::<String>::new(), "the program ends before it");
    face_from(&j.world, &mut j.h, "Setup3", "Face3", 11.0, 40.0);
    let lines = named(&j.world);
    assert!(lines.len() == 1 && lines[0].contains("'Setup2'"), "{lines:?}");
}
