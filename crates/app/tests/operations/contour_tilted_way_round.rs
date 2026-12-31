//! #9114: the way round of the reviewer's blocker job, split out of
//! `contour_tilted_entry_stock.rs` under the 400-line rule (the review fix
//! of 2026-12-30): one subject, moved verbatim, no test content changed.
//! The Ramp entry of a tilted frame is refused by the post, and the refusal
//! names the Plunge entry as the way round.
//!
//! Gate map (#9114): covers app::operation (generate), app::posting.
//!
//! Provenance: our own stepped fixture (`common::solid_part`) and our own
//! job from the review; no vendor material consulted.

use super::common::solid_part::{cap, rect, walls};
use super::contour_tilted_entry_stock::{BOX, TOOL};

use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, LoadMachine, SetSetupWcsFromPivot,
    SetStock,
};
use camcraft_app::geometry::Mesh;
use camcraft_app::links::Links;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef, Tilt};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

/// The BLOCKER job of the round-4 review (8216280839), rebuilt as a pin:
/// plate 60 x 40 x 10, boss 14 x 16 up to Z25, stock box 90 x 90 x 25,
/// 10 mm flat end mill (EM-1000-4FL), 2D Contour Outside, A -30.9, Ramp
/// entry, arc lead 4, plunge height 0, stepdown 2, Top 25, Bottom 10,
/// retract 60. The reviewer measured on the head: the post refuses the job
/// (its feeds cross at shared depth), while `main` posts it. The fix does
/// not make the job post - it names the Plunge entry as the way round, so
/// the refusal is not a dead end (coordinator comment 8212462995).
fn generate_blocker(entry: Entry3D) -> (camcraft_app::schema::Toolpath, World) {
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        LoadMachine::builtin(&world, "Horizontal 5-axis A/B (G550-style, MMS2)").expect("machine"),
    );
    let (o, b) = (rect(-30.0, -20.0, 30.0, 20.0), rect(-7.0, -8.0, 7.0, 8.0));
    let mut f = Vec::new();
    walls(&o, 0.0, 10.0, true, &mut f);
    cap(&o, None, 0.0, false, &mut f);
    cap(&o, Some(&b), 10.0, true, &mut f);
    walls(&b, 10.0, 25.0, true, &mut f);
    cap(&b, None, 25.0, true, &mut f);
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(f)));
    // The blocker's stock box: 90 x 90 x 25, its top at Top Z 25.
    let shape = StockShape::Box { dx: 2.0 * BOX, dy: 2.0 * BOX, dz: 25.0 };
    h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])).expect("pivot"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let mut links = Links { transition: None, ..Links::PLANAR };
    links.approach.plunge_height = 0.0;
    let op = OpParams::Contour {
        stock_to_leave: 0.0,
        // The traverse law of the mounted machine (#3084, #3100): the far
        // stock corner stands on the sphere of radius sqrt(2 * 45^2 + 25^2)
        // = 68.4 about the pivot, so the traverse rides over it at Z70.
        clearance_z: Height::fixed(70.0),
        retract_z: Height::fixed(60.0),
        top_z: Height::fixed(25.0),
        bottom_z: Height::fixed(10.0),
        stepdown: 2.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Arc { radius: 4.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        // The blocker's tilt: A -30.9.
        tilt: Some(Tilt { basis_version: 1, a_deg: -30.9, b_deg: 0.0, origin: [0.0; 3] }),
        links,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
        floor_stock: 0.0,
    };
    h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("part".into()), op).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));
    let e = model::find_by_name(&world, "C1").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("cached path");
    (tp, world)
}

/// #9114 review round 4, BLOCKER 1: the Ramp entry of the blocker job on a
/// tilted frame is refused by the post (its feeds cross at shared depth),
/// and the refusal names the Plunge entry as the way round. The Plunge row
/// of the same job carries no way-round note: the note belongs to the
/// refused entry kinds only.
#[test]
fn the_ramp_entry_refusal_names_the_plunge_way_round() {
    let (tp, world) = generate_blocker(Entry3D::Ramp);
    let crosses = tp.warnings.iter().filter(|w| matches!(w, Warning::Crossing { .. })).count();
    // The BLOCKER's premise: the head refuses the job. If this row ever
    // posts, the premise broke and the pin says so.
    assert!(
        crosses > 0,
        "premise broke: the blocker job carries no Crossing on this head; warnings {:?}",
        tp.warnings
    );
    let note = tp.path.notes.iter().find(|n| n.contains("way round")).cloned().unwrap_or_default();
    assert!(!note.is_empty(), "the refusal names no way round; notes {:?}", tp.path.notes);
    assert!(note.starts_with("Ramp entry on a tilted frame"), "the note does not name the entry kind: {note}");
    assert!(note.contains("Plunge entry"), "the note does not name the Plunge way round: {note}");
    // The fix names the way round; it does not make the job post.
    assert!(posting::post_setup_unwritten(&world).is_err(), "the post accepted the refused job");
    // The control: the Plunge entry of the same job carries no way-round
    // note - the note belongs to the refused entry kinds only. Its post
    // verdict is not pinned here: the blocker job on `main` posted with
    // the Ramp entry, and this row only pins that the note does not leak.
    let (plunge, _) = generate_blocker(Entry3D::Plunge);
    assert!(
        !plunge.path.notes.iter().any(|n| n.contains("way round")),
        "the way-round note leaked into the Plunge row; notes {:?}",
        plunge.path.notes
    );
}
