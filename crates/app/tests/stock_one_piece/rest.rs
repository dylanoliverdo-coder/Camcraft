//! A rest operation in a setup that is placed "Same as" an earlier one reads the cuts of that one, past
//! the empty setups between them. So the two are one piece.
//! Provenance: our own tests; the plate is the one of `rest_across_setups`.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, ImportModel, SetSetupRelative, SetStockMaterial};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::stock_one_piece::pieces;
use camcraft_app::{model, setup_stock, tools::catalog};

use super::doc::*;
use super::held::{one, problems};

/// A 40 x 40 x 20 plate with a pocket of 20 x 20 down to Z10.
fn plate() -> Mesh {
    let (outer, inner) = (cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 20.0)), cube(Point3::new(-10.0, -10.0, 10.0), Point3::new(10.0, 10.0, 20.0)));
    let mut facets: Vec<Triangle> = [&outer, &inner].into_iter().flat_map(|m| m.facets[0..2].iter().chain(&m.facets[4..12]).copied()).collect();
    let ring = |r: f64| [(-r, -r), (r, -r), (r, r), (-r, r)].map(|(x, y)| Point3::new(x, y, 20.0));
    let (o, i) = (ring(20.0), ring(10.0));
    for k in 0..4 {
        let n = (k + 1) % 4;
        facets.extend([Triangle::new(o[k], o[n], i[n]), Triangle::new(o[k], i[n], i[k])]);
    }
    Mesh::from_facets(facets)
}

fn pocket(d: &mut Doc, setup: usize, tool: &str, depth: f64, rest: bool) {
    d.on(setup);
    let p = OpParams::Pocket3D {
        pass_start: Default::default(),
        links: camcraft_app::links::Links::ROUGH3D,
        stepover: if rest { 2.0 } else { 4.0 },
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(20.0),
        bottom_z: Height::fixed(depth),
        stepdown: 5.0,
        feed: 1500.0,
        plunge_feed: 400.0,
        climb: true,
        strategy: PocketStrategy::Zigzag,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        rest_rough: rest,
        optimal_load: camcraft_app::load::load_of_degrees(60.0),
        feed_opt: false,
        shell: false,
        method: camcraft_app::machining2d::AdaptiveMethod::Spiral,
        picks: Default::default(),
    };
    let made = CreateOperation::new(&d.w, &format!("Op{setup}"), tool, SrcRef::Entity("part".to_owned()), p).expect("a pocket");
    d.h.execute(&d.w, made);
}

/// Setup1 roughs the pocket, Setup2 is an empty copy, Setup3 is "Same as" Setup1 and cuts the rest. Brass
/// everywhere, and then steel on Setup1 where `steel`.
fn job(steel: bool) -> Doc {
    let mut d = Doc::new();
    for t in ["EM-0800-4FL", "EM-0400-2FL"] {
        let tool = catalog().into_iter().find(|(n, _)| *n == t).map(|(_, t)| t).expect("tool");
        d.h.execute(&d.w, AddTool::new(&d.w, t, tool).expect("tool"));
    }
    d.h.execute(&d.w, ImportModel::from_mesh("part", plate()));
    d.setup(None);
    d.on(1);
    let block = camcraft_app::commands::SetStock::new(&d.w, camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, Default::default()).expect("stock");
    d.h.execute(&d.w, block);
    d.material(1, BRASS);
    d.setup(Some(1));
    d.setup(Some(1));
    d.h.execute(&d.w, SetSetupRelative::link(&d.w, "Setup3", "Setup1", [0.0; 3]).expect("same as"));
    pocket(&mut d, 1, "EM-0800-4FL", 12.0, false);
    pocket(&mut d, 3, "EM-0400-2FL", 10.0, true);
    if steel {
        d.h.execute(&d.w, SetStockMaterial::of(&d.w, Some("Setup1"), STEEL).expect("steel"));
    }
    d
}

/// The length of the cut in Setup3 under the top of the stock.
fn rest_length(d: &Doc) -> f64 {
    let d = d.generated();
    let path = model::find_by_name(&d.w, "Op3").and_then(|e| model::toolpath_of(&d.w, &e)).expect("a path").path;
    let under = |m: &&camcraft_app::cl::Move| m.kind != MoveKind::Rapid && m.from.z.max(m.to.z) < 20.0 - 1e-6;
    path.moves.iter().filter(under).map(|m| (m.to.x - m.from.x).hypot(m.to.y - m.from.y).hypot(m.to.z - m.from.z)).sum()
}

/// The own stock of the empty setup between them changes nothing for the rest operation: it reads Setup1.
#[test]
fn a_linked_setup_is_on_the_piece_that_its_rest_operation_reads() {
    let mut d = job(true);
    let with_no_pick = rest_length(&d);
    assert_eq!(problems(&d.w).len(), 1, "nobody picked a source");
    d.own(2);
    println!("CASE 1 | cut {with_no_pick:.1}, with the own stock of Setup2 {:.1} | {:?}", rest_length(&d), d.program().map(|t| words(&t)));
    assert!((rest_length(&d) - with_no_pick).abs() < 1e-6, "it still reads the cut of Setup1");
    let piece = one(&d);
    assert_eq!(piece.0.iter().map(|s| s.setup.as_str()).collect::<Vec<_>>(), ["Setup1", "Setup3"]);
    assert_eq!((piece.facts().as_str(), piece.with_own_stock()), ("Setup3 cuts what Setup1 leaves behind", Some("Setup3")));
    d.own(3);
    assert!(pieces(&d.w).is_empty());
    assert!(rest_length(&d) > with_no_pick + 1.0, "it reads its own block now");
    // Setup3 takes over what Setup2 leaves behind by its word: the body of Setup1 still comes in.
    d.takes(3);
    assert_eq!(one(&d).0.len(), 3);
    // One material: no word.
    let mut d = job(false);
    d.own(2);
    assert!(pieces(&d.w).is_empty());
}

/// The rest operation reads its own block behind a cut in Setup2, or behind another block that the user set
/// there. The metal is another question: behind the cut it is the one of Setup2, and behind the empty block
/// the body of Setup1 still comes in.
#[test]
fn the_metal_of_a_linked_setup_is_not_what_its_rest_operation_reads() {
    let past = rest_length(&job(false));
    let mut cut = job(true);
    cut.own(2);
    pocket(&mut cut, 2, "EM-0800-4FL", 15.0, false);
    let mut block = job(true);
    block.on(2);
    let higher = camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 40.0, dz: 25.0 };
    let set = camcraft_app::commands::SetStock::new(&block.w, higher, Default::default()).expect("another block");
    block.h.execute(&block.w, set);
    block.own(2);
    for (what, d, holds) in [("a cut in Setup2", cut, false), ("another block in Setup2", block, true)] {
        assert!(rest_length(&d) > past + 1.0, "{what}: {} and {past}", rest_length(&d));
        assert_eq!(!problems(&d.w).is_empty(), holds, "{what}: {:?}", problems(&d.w));
    }
}

/// Setup3 is "Same as" Setup1 with a turn, so its page says "What Setup2 leaves behind", and the simulation
/// brings the stock of Setup1. Each of the two can be the block, so a cut is compared with both.
#[test]
fn a_linked_setup_that_is_turned_is_compared_with_both_blocks() {
    let job = |first, second| {
        let mut d = Doc::blocks(&[BRASS]);
        d.part();
        d.face_to(1, Some(19.0));
        d.setup(Some(1));
        d.setup(Some(1));
        d.h.execute(&d.w, SetSetupRelative::link(&d.w, "Setup3", "Setup1", [180.0, 0.0, 0.0]).expect("same as"));
        d.face(3);
        d.own(2);
        d.material(1, first);
        d.material(2, second);
        assert_eq!(setup_stock::describe(&d.w, "Setup3").as_deref(), Some("What Setup2 leaves behind"));
        d
    };
    let d = job(BRASS, STEEL);
    assert_eq!((one(&d).0.len(), one(&d).facts().as_str()), (3, "Setup3 cuts what Setup2 leaves behind"));
    let d = job(STEEL, BRASS);
    assert_eq!((one(&d).0.len(), one(&d).facts().as_str()), (3, "Setup3 cuts what Setup1 leaves behind"));
    assert!(pieces(&job(BRASS, BRASS).w).is_empty());
}

/// The own stock of the linked setup itself: the rest operation reads its own block after the pick, also
/// where the page had that line marked before. So it can cut more.
#[test]
fn the_own_stock_of_a_linked_setup_makes_the_rest_operation_cut_more() {
    let mut d = job(false);
    assert_eq!(setup_stock::describe(&d.w, "Setup3").as_deref(), Some("Its own stock"));
    let before = rest_length(&d);
    d.own(3);
    assert_eq!(setup_stock::describe(&d.w, "Setup3").as_deref(), Some("Its own stock"));
    println!("CASE 2 | cut {before:.1}, with its own stock {:.1}", rest_length(&d));
    assert!(rest_length(&d) > before + 1.0);
}
