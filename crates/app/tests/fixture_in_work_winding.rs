//! #9034: the winding of a fixture's facets decides nothing about steel in
//! the work. A fixture of two bodies that wind in different ways is refused
//! in the work and quiet on it, as one with a single winding is. A surface
//! that is drawn on both sides has no inside, and the gate says so.
//! Provenance: our own plate and strap over plain clamping practice
//! (machine-tool handbooks); no vendor material consulted.
//!
//! Gate map (#9034): covers app::fixture_in_work, app::fixture_clash.
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, MarkOperationReviewed, SetStock, TagFixture};
use camcraft_app::fixture_in_work::{FIXTURE_IN_WORK, InWork, NOT_JUDGED, judge};
use camcraft_app::geometry::import::{Format, parse_model_graded};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_sim::fixture_mesh::FixtureMesh;

const TOOL: &str = "EM-0600-4FL";

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The box `lo` to `hi`, its facets outward or inward.
fn body(lo: Point3, hi: Point3, outward: bool) -> Vec<Triangle> {
    let all = cube(lo, hi).facets;
    all.iter().map(|t| if outward { *t } else { Triangle::new(t.a, t.c, t.b) }).collect()
}

/// `tris` with each facet a second time in the other winding.
fn both_sides(tris: &[Triangle]) -> Vec<Triangle> {
    tris.iter().flat_map(|t| [*t, Triangle::new(t.a, t.c, t.b)]).collect()
}

/// The part 100 x 20, Z 0..10, in its block 104 x 24, Z 0..12, one face pass
/// over the stock in Setup1, and `steel` as its one fixture.
fn job(steel: Vec<Triangle>) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(p(-50.0, -10.0, 0.0), p(50.0, 10.0, 10.0))));
    let block = StockShape::Box { dx: 104.0, dy: 24.0, dz: 12.0 };
    h.execute(&world, SetStock::new(&world, block, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 4.0,
        clearance_z: Height::fixed(40.0),
        cut_z: Height::fixed(23.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Face1", TOOL, SrcRef::Stock, face).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(steel)));
    h.execute(&world, TagFixture::new(&world, "bar", Some("Setup1")).expect("tag"));
    // #10060: a bar in the block asks at its tag. The user confirms, and the gate is read.
    if let Ok(review) = MarkOperationReviewed::new(&world, "Face1") {
        h.execute(&world, review);
    }
    world
}

/// A base plate clear under the work, and a strap `half` long to each side in
/// Y from `z0` up, each with its own winding.
fn plate_and_strap(half: f64, z0: f64, plate_out: bool, strap_out: bool) -> Vec<Triangle> {
    let mut all = body(p(-60.0, -60.0, -40.0), p(60.0, 60.0, -10.0), plate_out);
    all.extend(body(p(-7.0, -half, z0), p(9.0, half, z0 + 10.0), strap_out));
    all
}

fn quiet(found: &InWork) -> bool {
    found.problems.is_empty() && found.not_judged.is_none()
}

const WINDINGS: [(bool, bool); 4] = [(true, true), (false, false), (true, false), (false, true)];

#[test]
fn a_strap_in_the_work_is_held_for_each_winding() {
    for (plate, strap) in WINDINGS {
        // Long: the surfaces only cross. Short: it stands in the work.
        for (half, z0) in [(50.0, 5.0), (8.0, 5.0), (8.0, 1.0)] {
            let world = job(plate_and_strap(half, z0, plate, strap));
            let found = judge(&world).problems;
            let what = format!("plate {plate}, strap {strap}, {half} mm from Z {z0}: {found:?}");
            assert!(found.len() == 1 && found[0].contains("the part 'part'") && found[0].contains("the stock '"), "{what}");
            let Err(why) = posting::post_setup_unwritten(&world) else { panic!("the job posts: {what}") };
            assert!(why.contains(FIXTURE_IN_WORK), "{why}");
        }
    }
}

#[test]
fn a_strap_on_the_stock_is_quiet_for_each_winding() {
    for (plate, strap) in WINDINGS {
        for half in [50.0, 10.0] {
            let found = judge(&job(plate_and_strap(half, 12.0, plate, strap)));
            assert!(quiet(&found), "plate {plate}, strap {strap}, {half} mm: {found:?}");
        }
    }
}

#[test]
fn a_fixture_a_hair_smaller_than_the_block_is_held() {
    // Each face is 0.02 mm under the block's: the outer side of each facet
    // is out of the block, and no two facets cross.
    for out in [true, false] {
        let found = judge(&job(body(p(-51.98, -11.98, 0.02), p(51.98, 11.98, 11.98), out))).problems;
        assert!(found.len() == 1 && found[0].contains("the stock '"), "outward {out}: {found:?}");
    }
    let same = judge(&job(body(p(-52.0, -12.0, 0.0), p(52.0, 12.0, 12.0), true))).problems;
    assert!(same.len() == 1 && same[0].contains("the stock '"), "the same box: {same:?}");
}

#[test]
fn a_surface_drawn_on_both_sides_is_never_read_as_clear() {
    let strap = |half: f64, z0: f64| both_sides(&body(p(-7.0, -half, z0), p(9.0, half, z0 + 10.0), true));
    // Across the work, and a box round the whole block.
    let round = both_sides(&body(p(-80.0, -40.0, -5.0), p(80.0, 40.0, 30.0), true));
    for (what, steel) in [("strap", strap(50.0, 5.0)), ("round", round)] {
        let said = posting::verification_report(&job(steel)).not_judged.unwrap_or_default();
        assert!(said.contains(NOT_JUDGED) && said.contains("fixture 'bar' against the part 'part'"), "{what}: {said}");
        assert!(said.contains("fixture 'bar' against the stock '"), "{what}: {said}");
    }
    // A facet with its two sides in the work is steel in it all the same.
    assert_eq!(judge(&job(strap(8.0, 1.0))).problems.len(), 1);
    // On the stock the boxes only touch: there is nothing to say.
    let on = judge(&job(strap(50.0, 12.0)));
    assert!(quiet(&on), "{on:?}");
}

#[test]
fn two_bodies_that_share_a_face_are_judged() {
    // The shared face is in the mesh in the two windings, and it is a wall
    // inside the steel: the strap is held, not only named.
    let halves = |z0: f64| {
        let mut all = body(p(-7.0, -50.0, z0), p(9.0, 0.0, z0 + 10.0), true);
        // The mirror of the first half, so that the shared facets pair.
        let mirror = |q: Point3| p(q.x, -q.y, q.z);
        let other: Vec<_> = all.iter().map(|t| Triangle::new(mirror(t.a), mirror(t.c), mirror(t.b))).collect();
        all.extend(other);
        all
    };
    let found = judge(&job(halves(5.0)));
    assert!(found.problems.len() == 1 && found.not_judged.is_none(), "{found:?}");
    let found = judge(&job(halves(12.0)));
    assert!(quiet(&found), "on the stock: {found:?}");
}

/// #9147: the wall of a cavity winds the other way than the outside of its
/// body. The fixture is held by its steel, and never only named.
#[test]
fn a_fixture_with_a_cavity_is_judged() {
    for out in [true, false] {
        let hollow = |lo: Point3, hi: Point3, wall: f64| {
            let mut all = body(lo, hi, out);
            all.extend(body(p(lo.x + wall, lo.y + wall, lo.z + wall), p(hi.x - wall, hi.y - wall, hi.z - wall), !out));
            all
        };
        for half in [50.0, 8.0] {
            let strap = |z0: f64| hollow(p(-7.0, -half, z0), p(9.0, half, z0 + 10.0), 2.0);
            let world = job(strap(5.0));
            let found = judge(&world);
            let what = format!("outward {out}, {half} mm: {found:?}");
            assert!(found.problems.len() == 1 && found.not_judged.is_none(), "{what}");
            assert!(found.problems[0].contains("the part 'part'") && found.problems[0].contains("the stock '"), "{what}");
            let Err(why) = posting::post_setup_unwritten(&world) else { panic!("the job posts: {what}") };
            assert!(why.contains(FIXTURE_IN_WORK), "{why}");
            let found = judge(&job(strap(12.0)));
            assert!(quiet(&found), "on the stock, outward {out}, {half} mm: {found:?}");
        }
        // The whole block stands free in the cavity: no steel is in the work.
        let found = judge(&job(hollow(p(-80.0, -40.0, -30.0), p(80.0, 40.0, 40.0), 20.0)));
        assert!(quiet(&found), "round the block, outward {out}: {found:?}");
    }
}

/// Each face of the box split on the other diagonal, still outward.
fn other_diagonal(lo: Point3, hi: Point3) -> Vec<Triangle> {
    let p = [
        Point3::new(lo.x, lo.y, lo.z),
        Point3::new(hi.x, lo.y, lo.z),
        Point3::new(hi.x, hi.y, lo.z),
        Point3::new(lo.x, hi.y, lo.z),
        Point3::new(lo.x, lo.y, hi.z),
        Point3::new(hi.x, lo.y, hi.z),
        Point3::new(hi.x, hi.y, hi.z),
        Point3::new(lo.x, hi.y, hi.z),
    ];
    let quads = [(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4), (2, 3, 7, 6), (1, 2, 6, 5), (3, 0, 4, 7)];
    let mut facets = Vec::with_capacity(12);
    for (a, b, c, d) in quads {
        facets.push(Triangle::new(p[a], p[b], p[d]));
        facets.push(Triangle::new(p[b], p[c], p[d]));
    }
    facets
}

/// #9146 rows 2 and 3: the second copy is not the same triangles.
#[test]
fn a_second_copy_with_other_facets_is_named_not_judged() {
    let lo = p(-7.0, -50.0, 5.0);
    let hi = p(9.0, 50.0, 15.0);
    let strap = body(lo, hi, true);
    let named = |steel: Vec<Triangle>, what: &str| {
        let said = posting::verification_report(&job(steel)).not_judged.unwrap_or_default();
        assert!(
            said.contains(NOT_JUDGED) && said.contains("fixture 'bar' against the part 'part'"),
            "{what}: {said}"
        );
        assert!(said.contains("fixture 'bar' against the stock '"), "{what}: {said}");
    };
    let other: Vec<_> = other_diagonal(lo, hi).iter().map(|t| Triangle::new(t.a, t.c, t.b)).collect();
    named([strap.clone(), other].concat(), "the other diagonal");
    let d = 0.001;
    let smaller = body(p(lo.x + d, lo.y + d, lo.z + d), p(hi.x - d, hi.y - d, hi.z - d), false);
    named([strap, smaller].concat(), "0.001 mm smaller on each side");
}

/// #9146: two closed solids of our own test data have a few facets beside a
/// sharp edge, with less steel under them than the sample reaches (13 of
/// 117494 and 4 of 10260). The two are no sheets.
#[test]
fn a_closed_model_with_sharp_edges_is_no_sheet() {
    for name in ["plate/interface_plate_y.step", "twisted_flank.step"] {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models").join(name);
        let data = std::fs::read(file).expect("model file");
        let model = parse_model_graded(&data, Format::Step).expect("imports");
        let mesh = FixtureMesh::build(&model.mesh.facets).expect("closed");
        assert!(!mesh.has_sheet(), "{name}");
    }
}
