//! #9318: a Circular ring link that lifts and rapids across the uncut core
//! left in its centre must be held by `RapidInStock` or stay above the core,
//! never posting silently through uncut stock.
//!
//! Provenance: self-made box stock and catalog tools matching the issue #9318
//! steps, specced from the Prime Directive; no vendor material.

use super::common::solid_part::{cap, circle, rect, walls};

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock, SetUnits};
use camcraft_app::cl::MoveKind;
use camcraft_app::drilling::Hole;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::links::Link;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{self, Height, OpParams, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::units::Unit;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use camcraft_app::{model, posting};

const FACE_TOOL: &str = "EM-1000-4FL";
const CIRC_TOOL: &str = "EM-0600-4FL";

fn tool_from_catalog(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool")
}

/// Case 1 of #9318: Face at Z 12.598, then Circular with centre (1, -1),
/// radius 6.325, retract 10.998, KeepDown pass link, Arc entry. The lifted
/// ring link at Z 10.998 crosses the standing 0.325 mm core at (1, -1).
#[test]
fn circular_lifted_ring_link_through_core_after_face_cannot_post_silent() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetUnits::new(&world, Unit::Inches).expect("inches"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 70.0, dy: 56.0, dz: 13.0 }, Location::default()).expect("stock"));

    let face_tool = tool_from_catalog(FACE_TOOL);
    let mut circ_tool = tool_from_catalog(CIRC_TOOL);
    circ_tool.center_cutting = true;
    circ_tool.flute_len = 25.0;
    h.execute(&world, AddTool::new(&world, FACE_TOOL, face_tool).expect("face tool"));
    h.execute(&world, AddTool::new(&world, CIRC_TOOL, circ_tool).expect("circ tool"));

    let mut face = operation::seed_params(OpType::Face.ordinal());
    if let OpParams::Face { clearance_z, cut_z, .. } = &mut face {
        *clearance_z = Height::fixed(40.0);
        *cut_z = Height::fixed(12.598);
    }
    h.execute(&world, CreateOperation::new(&world, "F1", FACE_TOOL, SrcRef::Stock, face).expect("create face"));
    h.execute(&world, GenerateOperation::new(&world, "F1").expect("gen face"));

    let mut circ = operation::seed_params(OpType::Circular.ordinal());
    if let OpParams::Circular {
        center,
        radius,
        vault,
        stepover,
        stock_to_leave,
        clearance_z,
        retract_z,
        top_z,
        bottom_z,
        stepdown,
        entry,
        links,
        ..
    } = &mut circ
    {
        *center = Point2::new(1.0, -1.0);
        *radius = 6.325;
        *vault = false;
        *stepover = 2.972;
        *stock_to_leave = 0.0;
        *clearance_z = Height::fixed(22.0);
        *retract_z = Some(Height::fixed(10.998));
        *top_z = Height::fixed(10.0);
        *bottom_z = Height::fixed(7.01);
        *stepdown = 5.994;
        *entry = Entry3D::Arc;
        links.level = Link::Clearance;
        links.pass = Link::KeepDown;
        links.approach.plunge_height = 2.0;
        links.transition = None;
    }
    h.execute(&world, CreateOperation::new(&world, "C1", CIRC_TOOL, SrcRef::Stock, circ).expect("create circ"));
    h.execute(&world, GenerateOperation::new(&world, "C1").expect("gen circ"));

    let e = model::find_by_name(&world, "C1").expect("C1");
    let tp = model::toolpath_of(&world, &e).expect("cached path");
    assert!(
        tp.warnings.contains(&Warning::RapidInStock { at: 7 }),
        "lifted link rapid across uncut core must emit RapidInStock at move 7: {:?}",
        tp.warnings
    );
    assert!(posting::post_setup_unwritten(&world).is_err(), "unsafe rapid through core must not post");

    // Control: raising retract above faced stock clears the rapid warning and posts.
    let mut ctrl_circ = operation::seed_params(OpType::Circular.ordinal());
    if let OpParams::Circular {
        center,
        radius,
        vault,
        stepover,
        stock_to_leave,
        clearance_z,
        retract_z,
        top_z,
        bottom_z,
        stepdown,
        entry,
        links,
        ..
    } = &mut ctrl_circ
    {
        *center = Point2::new(1.0, -1.0);
        *radius = 6.325;
        *vault = false;
        *stepover = 2.972;
        *stock_to_leave = 0.0;
        *clearance_z = Height::fixed(22.0);
        *retract_z = Some(Height::fixed(13.5));
        *top_z = Height::fixed(10.0);
        *bottom_z = Height::fixed(7.01);
        *stepdown = 5.994;
        *entry = Entry3D::Arc;
        links.level = Link::Clearance;
        links.pass = Link::KeepDown;
        links.approach.plunge_height = 2.0;
        links.transition = None;
    }
    h.execute(&world, CreateOperation::new(&world, "C2", CIRC_TOOL, SrcRef::Stock, ctrl_circ).expect("create ctrl circ"));
    h.execute(&world, GenerateOperation::new(&world, "C2").expect("gen ctrl circ"));
    let e2 = model::find_by_name(&world, "C2").expect("C2");
    let tp2 = model::toolpath_of(&world, &e2).expect("cached path 2");
    assert!(
        !tp2.warnings.iter().any(|w| matches!(w, Warning::RapidInStock { .. })),
        "retract above stock top must clear RapidInStock: {:?}",
        tp2.warnings
    );
}

/// Case 2 of #9318: Circular from box stock Z13, non-centre-cutting 6 mm tool,
/// radius 7.116, retract 12, Retract/Retract links, Plunge entry + Helix transition.
#[test]
fn circular_retract_ring_link_through_core_names_rapid_in_stock() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 70.0, dy: 56.0, dz: 13.0 }, Location::default()).expect("stock"));

    let mut circ_tool = tool_from_catalog(CIRC_TOOL);
    circ_tool.center_cutting = false;
    h.execute(&world, AddTool::new(&world, CIRC_TOOL, circ_tool).expect("circ tool"));

    let mut circ = operation::seed_params(OpType::Circular.ordinal());
    if let OpParams::Circular {
        center,
        radius,
        vault,
        stepover,
        stock_to_leave,
        clearance_z,
        retract_z,
        top_z,
        bottom_z,
        stepdown,
        entry,
        links,
        ..
    } = &mut circ
    {
        *center = Point2::new(1.0, -1.0);
        *radius = 7.116;
        *vault = false;
        *stepover = 3.0;
        *stock_to_leave = 0.0;
        *clearance_z = Height::fixed(22.0);
        *retract_z = Some(Height::fixed(12.0));
        *top_z = Height::fixed(10.0);
        *bottom_z = Height::fixed(4.0);
        *stepdown = 2.0;
        *entry = Entry3D::Plunge;
        links.level = Link::Retract;
        links.pass = Link::Retract;
        links.approach.plunge_height = 6.0;
        links.transition = Some(Entry3D::Helix);
    }
    h.execute(&world, CreateOperation::new(&world, "C1", CIRC_TOOL, SrcRef::Stock, circ).expect("create circ"));
    h.execute(&world, GenerateOperation::new(&world, "C1").expect("gen circ"));

    let e = model::find_by_name(&world, "C1").expect("C1");
    let tp = model::toolpath_of(&world, &e).expect("cached path");
    assert!(
        tp.warnings.contains(&Warning::RapidInStock { at: 11 }),
        "retract link rapid across uncut core must emit RapidInStock at move 11: {:?}",
        tp.warnings
    );
    assert!(
        !tp.warnings.iter().any(|w| matches!(w, Warning::RapidInStock { at } if *at != 11)),
        "later rapids at Z12 above Level 0 Z10 floor stay clean: {:?}",
        tp.warnings
    );
    assert!(posting::post_setup_unwritten(&world).is_err(), "unsafe rapid through core must not post");
}

/// Case 3, from a comment on #9318: the core stands 6.4 mm over the tip of rapid 7.
/// The inner ring (moves 9 and 10) then cuts it to Z10, so the later rapids at
/// Z10.2 (moves 12 and 24) are clear.
#[test]
fn a_ring_link_deep_under_the_top_of_the_core_is_held() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 70.0, dy: 56.0, dz: 17.0 }, Location::default()).expect("stock"));
    for name in [FACE_TOOL, CIRC_TOOL] {
        let tool = Tool { flute_len: 25.0, center_cutting: true, ..tool_from_catalog(name) };
        h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    let mut face = operation::seed_params(OpType::Face.ordinal());
    if let OpParams::Face { clearance_z, cut_z, .. } = &mut face {
        (*clearance_z, *cut_z) = (Height::fixed(40.0), Height::fixed(16.6));
    }
    h.execute(&world, CreateOperation::new(&world, "F1", FACE_TOOL, SrcRef::Stock, face).expect("create face"));
    h.execute(&world, GenerateOperation::new(&world, "F1").expect("generate face"));
    let mut circ = operation::seed_params(OpType::Circular.ordinal());
    if let OpParams::Circular { center, radius, vault, stepover, stock_to_leave, clearance_z, retract_z, top_z, bottom_z, stepdown, entry, links, .. } = &mut circ {
        (*center, *radius, *vault) = (Point2::new(1.0, -1.0), 6.286, false);
        (*stepover, *stepdown, *stock_to_leave) = (2.85, 6.0, 0.0);
        (*clearance_z, *retract_z) = (Height::fixed(22.0), Some(Height::fixed(10.2)));
        (*top_z, *bottom_z) = (Height::fixed(10.0), Height::fixed(4.0));
        *entry = Entry3D::Plunge;
        (links.level, links.pass, links.transition) = (Link::Retract, Link::Retract, Some(Entry3D::Helix));
        links.approach.plunge_height = 15.0;
    }
    h.execute(&world, CreateOperation::new(&world, "C1", CIRC_TOOL, SrcRef::Stock, circ).expect("create circular"));
    h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate circular"));
    let e = model::find_by_name(&world, "C1").expect("operation");
    let tp = model::toolpath_of(&world, &e).expect("cached path");
    let held: Vec<usize> = tp.warnings.iter().filter_map(|w| if let Warning::RapidInStock { at } = w { Some(*at) } else { None }).collect();
    assert_eq!(held, [7], "{:?}", tp.warnings);
    assert!(posting::post_setup_unwritten(&world).is_err(), "it must not post");
}

/// #9338 pre-read: a hop below the top of a round bar, through the open air at a
/// corner of its box, is clean. A hop from one corner to the next goes through
/// the bar and is held.
#[test]
fn a_low_hop_through_the_air_beside_a_round_bar_is_clean() {
    for (name, a, b, held) in [("air", (42.0, 42.0), (49.0, 35.0), false), ("bar", (42.0, 42.0), (42.0, -42.0), true)] {
        let world = new_world();
        let mut h = History::default();
        // The law reads the outline of the stock for a part source.
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 10.0))));
        h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 100.0, height: 20.0 }, Location::default()).expect("stock"));
        h.execute(&world, AddTool::new(&world, "DR-0600", tool_from_catalog("DR-0600")).expect("tool"));
        let mut drill = operation::seed_params(OpType::Drill.ordinal());
        if let OpParams::Drill { clearance_z, retract_z, top_z, bottom_z, holes, .. } = &mut drill {
            (*clearance_z, *retract_z) = (Height::fixed(35.0), Some(Height::fixed(12.0)));
            (*top_z, *bottom_z) = (Height::fixed(10.0), Some(Height::fixed(4.0)));
            *holes = [a, b]
                .map(|(x, y)| Hole { xy: Point2::new(x, y), radius: 3.0, entry_z: 10.0, floor_z: 4.0, through: false, stepped: false })
                .to_vec();
        }
        h.execute(&world, CreateOperation::new(&world, "D1", "DR-0600", SrcRef::Entity("part".into()), drill).expect("create drill"));
        h.execute(&world, GenerateOperation::new(&world, "D1").expect("generate drill"));
        let e = model::find_by_name(&world, "D1").expect("operation");
        let tp = model::toolpath_of(&world, &e).expect("cached path");
        let low = |m: &camcraft_app::cl::Move| m.kind == MoveKind::Rapid && m.from.z.max(m.to.z) < 20.0 && (m.from.y - m.to.y).abs() > 1.0;
        assert!(tp.path.moves.iter().any(low), "{name}: the job has a sideways rapid below the top of the bar");
        assert_eq!(tp.warnings.iter().any(|w| matches!(w, Warning::RapidInStock { .. })), held, "{name}: {:?}", tp.warnings);
        assert_eq!(posting::post_setup_unwritten(&world).is_err(), held, "{name}: {:?}", tp.warnings);
    }
}

/// #9338 review, a whole job: a Circular that cuts a notch at the rim of a round
/// bar. Its ring links below the top of the bar are in the air beside it.
#[test]
fn a_notch_at_the_rim_of_a_round_bar_posts() {
    let world = new_world();
    let mut h = History::default();
    let (o, i) = (circle((0.0, 0.0), 40.0, 128), circle((0.0, 0.0), 10.0, 128));
    let mut f = Vec::new();
    walls(&o, 0.0, 10.0, true, &mut f);
    walls(&i, 0.0, 10.0, false, &mut f);
    cap(&o, Some(&i), 0.0, false, &mut f);
    cap(&o, Some(&i), 10.0, true, &mut f);
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(f)));
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 100.0, height: 13.0 }, Location::default()).expect("stock"));
    let tool = Tool { flute_len: 25.0, center_cutting: true, ..tool_from_catalog(CIRC_TOOL) };
    h.execute(&world, AddTool::new(&world, CIRC_TOOL, tool).expect("tool"));
    let mut circ = operation::seed_params(OpType::Circular.ordinal());
    if let OpParams::Circular { center, radius, stepover, clearance_z, retract_z, top_z, bottom_z, stepdown, links, .. } = &mut circ {
        (*center, *radius, *stepover, *stepdown) = (Point2::new(43.0, 43.0), 14.0, 3.0, 2.0);
        (*clearance_z, *retract_z) = (Height::fixed(25.0), Some(Height::fixed(12.0)));
        (*top_z, *bottom_z) = (Height::fixed(10.0), Height::fixed(4.0));
        (links.level, links.pass) = (Link::Retract, Link::Retract);
    }
    h.execute(&world, CreateOperation::new(&world, "C1", CIRC_TOOL, SrcRef::Entity("part".into()), circ).expect("create circular"));
    h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate circular"));
    let e = model::find_by_name(&world, "C1").expect("operation");
    let tp = model::toolpath_of(&world, &e).expect("cached path");
    let low = |m: &camcraft_app::cl::Move| m.kind == MoveKind::Rapid && m.from.z.max(m.to.z) < 13.0 && (m.from.x - m.to.x).abs() > 1.0;
    assert!(tp.path.moves.iter().any(low), "the job has a ring link below the top of the bar");
    assert!(!tp.warnings.iter().any(|w| matches!(w, Warning::RapidInStock { .. })), "{:?}", tp.warnings);
    assert!(posting::post_setup_unwritten(&world).is_ok(), "it posts: {:?}", tp.warnings);
}

/// #9338 review, a whole job: a Face, then a long Slot with its Retract between
/// the faced top and the raw top. Each level goes back over its own slot, and the
/// rim of that rapid is as wide as the slot. It was held from 500 mm.
#[test]
fn a_long_slot_with_a_retract_under_the_raw_top_posts() {
    for (length, level) in [(400.0, Link::Retract), (500.0, Link::Retract), (600.0, Link::KeepDown), (900.0, Link::Retract)] {
        let world = new_world();
        let mut h = History::default();
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: length + 60.0, dy: 160.0, dz: 13.0 }, Location::default()).expect("stock"));
        for name in [FACE_TOOL, CIRC_TOOL] {
            let tool = Tool { flute_len: 25.0, center_cutting: true, ..tool_from_catalog(name) };
            h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
        }
        let mut face = operation::seed_params(OpType::Face.ordinal());
        if let OpParams::Face { clearance_z, cut_z, .. } = &mut face {
            (*clearance_z, *cut_z) = (Height::fixed(40.0), Height::fixed(12.5));
        }
        h.execute(&world, CreateOperation::new(&world, "F1", FACE_TOOL, SrcRef::Stock, face).expect("create face"));
        h.execute(&world, GenerateOperation::new(&world, "F1").expect("generate face"));
        let mut slot = operation::seed_params(OpType::Slot.ordinal());
        if let OpParams::Slot { a, b, width, stock_to_leave, clearance_z, retract_z, top_z, bottom_z, stepdown, links, .. } = &mut slot {
            (*a, *b) = (Point2::new(-length / 2.0, 0.0), Point2::new(length / 2.0, 0.0));
            (*width, *stock_to_leave, *stepdown) = (6.0, 0.0, 2.0);
            (*clearance_z, *retract_z) = (Height::fixed(25.0), Some(Height::fixed(12.8)));
            (*top_z, *bottom_z) = (Height::fixed(12.5), Height::fixed(6.5));
            links.level = level;
        }
        h.execute(&world, CreateOperation::new(&world, "S1", CIRC_TOOL, SrcRef::Stock, slot).expect("create slot"));
        h.execute(&world, GenerateOperation::new(&world, "S1").expect("generate slot"));
        let e = model::find_by_name(&world, "S1").expect("operation");
        let tp = model::toolpath_of(&world, &e).expect("cached path");
        let low = |m: &camcraft_app::cl::Move| m.kind == MoveKind::Rapid && m.from.z.max(m.to.z) < 13.0 && (m.from.x - m.to.x).abs() > length - 10.0;
        assert!(tp.path.moves.iter().any(low), "{length} mm: the job has a rapid back over the slot under the raw top");
        assert!(!tp.warnings.iter().any(|w| matches!(w, Warning::RapidInStock { .. })), "{length} mm: {:?}", tp.warnings);
        assert!(posting::post_setup_unwritten(&world).is_ok(), "{length} mm: it posts: {:?}", tp.warnings);
    }
}

/// Case 1 on a modeled plate in the same stock. The later re-reads of the rapid
/// law then run: against the solid of the stock, and against what the Face
/// ahead left. None of them clears the thin core. A Retract between the faced top
/// (12.598) and the raw top (13) is held too, as it is over a wide core: the law
/// reads the raw top under the clearance plane.
#[test]
fn the_re_reads_of_a_modeled_part_do_not_clear_the_core() {
    let world = new_world();
    let mut h = History::default();
    let (o, i) = (rect(-35.0, -28.0, 35.0, 28.0), circle((1.0, -1.0), 6.525, 128));
    let mut f = Vec::new();
    walls(&o, 0.0, 10.0, true, &mut f);
    walls(&i, 0.0, 10.0, false, &mut f);
    cap(&o, Some(&i), 0.0, false, &mut f);
    cap(&o, Some(&i), 10.0, true, &mut f);
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(f)));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 70.0, dy: 56.0, dz: 13.0 }, Location::default()).expect("stock"));
    for name in [FACE_TOOL, CIRC_TOOL] {
        let tool = Tool { flute_len: 25.0, ..tool_from_catalog(name) };
        h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    let mut face = operation::seed_params(OpType::Face.ordinal());
    if let OpParams::Face { clearance_z, cut_z, .. } = &mut face {
        (*clearance_z, *cut_z) = (Height::fixed(40.0), Height::fixed(12.598));
    }
    h.execute(&world, CreateOperation::new(&world, "F1", FACE_TOOL, SrcRef::Stock, face).expect("create face"));
    h.execute(&world, GenerateOperation::new(&world, "F1").expect("generate face"));
    for (name, hop, held) in [("C1", 10.998, true), ("C2", 12.7, true), ("C3", 13.0, false)] {
        let mut circ = operation::seed_params(OpType::Circular.ordinal());
        if let OpParams::Circular { center, radius, stepover, clearance_z, retract_z, top_z, bottom_z, stepdown, entry, links, .. } = &mut circ {
            (*center, *radius, *stepover, *stepdown, *entry) = (Point2::new(1.0, -1.0), 6.325, 2.972, 5.994, Entry3D::Arc);
            (*clearance_z, *retract_z) = (Height::fixed(22.0), Some(Height::fixed(hop)));
            (*top_z, *bottom_z) = (Height::fixed(10.0), Height::fixed(7.01));
            (links.level, links.pass, links.transition) = (Link::Clearance, Link::KeepDown, None);
            links.approach.plunge_height = 2.0;
        }
        h.execute(&world, CreateOperation::new(&world, name, CIRC_TOOL, SrcRef::Entity("part".into()), circ).expect("create circular"));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate circular"));
        let e = model::find_by_name(&world, name).expect("operation");
        let tp = model::toolpath_of(&world, &e).expect("cached path");
        assert_eq!(tp.warnings.iter().any(|w| matches!(w, Warning::RapidInStock { .. })), held, "Retract {hop}: {:?}", tp.warnings);
    }
}
