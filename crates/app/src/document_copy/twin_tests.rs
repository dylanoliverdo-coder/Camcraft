//! The twin holds what the document holds, and what happens to it does not happen to
//! the document.
//! Provenance: our own tests.

use super::super::census::{Class, rows};
use super::{CARRIED, of, of_the_holds};
use crate::commands::{Command, CreateSetup, InsertVise, SetStock, VisePlacement};
use crate::schema::Location;
use crate::stock::StockShape;
use crate::{project, seat_check, vise};

/// A new component of the document stands in the list too. What is not carried is a
/// memo, which the twin makes again, or a count of the window.
#[test]
fn every_value_of_the_census_is_carried() {
    let by_hand = ["Name", "Facets", "StockDef", "Toolpath"];
    for r in rows() {
        let has = CARRIED.contains(&r.name) || by_hand.contains(&r.name);
        assert!(has || r.class == Class::Rederived || r.name == "ToolPickerRevisions", "{} is not in the twin", r.name);
    }
}

/// Each example project: the twin has the same values, the same file and the same
/// findings, and its stock has the same count.
#[test]
fn the_twin_of_an_example_is_the_example() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut files = vec![dir.join("first-4axis-part.camproj"), dir.join("first-router-part.camproj")];
    files.push(dir.join("catalog/2d/first-part/first-part.camproj"));
    files.push(dir.join("catalog/multiaxis/indexed/indexed.camproj"));
    files.push(dir.join("catalog/turning/bushing/bushing.camproj"));
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        let world = crate::world::new_world();
        project::open(&world, &text).expect("opens");
        let twin = of(&world);
        for r in rows() {
            let differs = r.compare.map(|c| c(&world, &twin)).unwrap_or_default();
            assert!(differs.is_empty(), "{}: {differs:?}", file.display());
        }
        assert_eq!(project::save_text(&world).expect("saves"), project::save_text(&twin).expect("saves"), "{}", file.display());
        assert_eq!(seat_check::findings(&world), seat_check::findings(&twin), "{}", file.display());
        // Without the moves the holds read the same, and only one setup goes without them.
        let holds = of_the_holds(&world);
        assert_eq!(seat_check::findings(&world), seat_check::findings(&holds), "{}", file.display());
        for (name, e) in crate::setup::operation_order(&world) {
            let read = |w: &flecs_ecs::prelude::World, e| crate::model::toolpath_of(w, e).map(|t| (t.path_sig(), t.pose_sig(), t.path.moves.len()));
            let there = crate::model::find_by_name(&holds, &name).expect("in the twin");
            let (a, b) = (read(&world, &e), read(&holds, &there));
            let one = crate::setup::names(&world).len() < 2;
            assert_eq!(a.map(|a| (a.0, a.1, if one { 0 } else { a.2 })), b, "{} {name}", file.display());
        }
    }
}

#[test]
fn a_command_on_the_twin_leaves_the_document() {
    let world = crate::world::new_world();
    CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1").apply(&world);
    SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 30.0 }, Location::default()).expect("stock").apply(&world);
    let was = project::save_text(&world).expect("saves");
    let twin = of(&world);
    SetStock::new(&twin, StockShape::Box { dx: 90.0, dy: 50.0, dz: 20.0 }, Location::default()).expect("stock").apply(&twin);
    let p = vise::size("125 mm").expect("125 mm").half_open();
    let fit = InsertVise::new(&twin, &p, Some("Setup1"), VisePlacement::FitStock).expect("fits");
    fit.apply(&twin);
    assert_eq!(project::save_text(&world).expect("saves"), was);
    // Built on the twin, it runs on the document.
    fit.apply(&world);
    assert!(crate::model::find_by_name(&world, fit.name()).is_some());
}

/// #9636: a face to size runs the feeds of its tool in the twin too, and stores the same ones.
#[test]
fn the_twin_has_the_marks_of_the_feeds_that_nobody_gave() {
    use crate::{commands::{AddTool, FaceToSize, FaceToSizeSpec}, model, open_feeds};
    let world = crate::world::new_world();
    let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog");
    AddTool::new(&world, "T", crate::tools::Tool { feed: 400.0, cutting: Vec::new(), ..mill }).expect("tool").apply(&world);
    let spec = FaceToSizeSpec::new(Some("F".into()), "T".into(), Some([80.0, 60.0, 20.0]), 0.0, -1.0, 0.5, 6.0, true, None, None);
    FaceToSize::new(&world, &spec).expect("face").apply(&world);
    let read = |w: &flecs_ecs::prelude::World| {
        let e = model::find_by_name(w, "F").expect("F");
        let feeds = |op: Option<crate::schema::Operation>| open_feeds::pair(&op.expect("an operation").params);
        (feeds(model::stored_operation_of(w, &e)), feeds(model::operation_of(w, &e)), open_feeds::of(w, &e))
    };
    assert_eq!(read(&world).1, Some((400.0, 100.0)));
    assert_eq!((read(&of(&world)), read(&of_the_holds(&world))), (read(&world), read(&world)));
}
