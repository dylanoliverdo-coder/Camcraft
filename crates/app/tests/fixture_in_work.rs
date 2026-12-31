//! #9034: a fixture that is drawn inside the part or inside the uncut
//! stock does not post silently. The move still warns and is never
//! refused; the post is refused by name, with both bodies and a point.
//! Steel that only touches, steel on a block that is already cut, and a
//! reference body beside the job stay quiet.
//! Provenance: our own bars and boxes over plain clamping practice
//! (machine-tool handbooks); no vendor material consulted.
//!
//! Gate map (#9034): covers app::fixture_in_work, app::fixture_clash,
//! app::posting (the `fixture_in_work` gate kind).
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::{
    AccessoryPlacement, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, EditOperationParams, GenerateOperation, History,
    ImportModel, InsertAccessory, MoveFixture, MoveModel, SetAccessory, SetSetupRelative, SetSetupStockSource, SetStock, TagFixture,
};
use camcraft_app::fixture_in_work::{CUT_STOCK_WHY, FIXTURE_IN_WORK, NOT_JUDGED, judge};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube, cylinder, quat_from_euler};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::probing::{ProbeDir, ProbeMode};
use camcraft_app::schema::Location;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

#[path = "common/moved_fixture.rs"]
mod moved_fixture;

const TOOL: &str = "EM-0600-4FL";

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn at(x: f64, y: f64, z: f64) -> Location {
    Location { pos: p(x, y, z), ..Location::default() }
}

fn face(cut_z: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 4.0,
        clearance_z: Height::fixed(40.0),
        cut_z: Height::fixed(cut_z),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn block(world: &World) -> SetStock {
    SetStock::new(world, StockShape::Box { dx: 104.0, dy: 24.0, dz: 12.0 }, at(0.0, 0.0, 0.0)).expect("stock")
}

fn face_op(world: &World, h: &mut History, name: &str, cut_z: f64) {
    h.execute(world, CreateOperation::new(world, name, TOOL, SrcRef::Stock, face(cut_z)).expect("create"));
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
}

/// The part 100 x 20, Z 0..10, in its block 104 x 24, Z 0..12, and one
/// face pass at `cut_z` in Setup1.
fn job(cut_z: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(p(-50.0, -10.0, 0.0), p(50.0, 10.0, 10.0))));
    h.execute(&world, block(&world));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    face_op(&world, &mut h, "Face1", cut_z);
    (world, h)
}

/// A bar across the part, `long` in Y and 20 wide, from `z0` to `z1`: 12
/// facets, and none of their centres is in the part or in the block when
/// the bar is long.
fn bar(world: &World, h: &mut History, long: f64, z0: f64, z1: f64, setup: &str) {
    h.execute(world, ImportModel::from_mesh("bar", cube(p(-10.0, -long / 2.0, z0), p(10.0, long / 2.0, z1))));
    h.execute(world, TagFixture::new(world, "bar", Some(setup)).expect("tag"));
}

fn problems(world: &World) -> Vec<String> {
    judge(world).problems
}

/// The refusal of this clause in the post gate's report.
fn held(world: &World) -> Vec<String> {
    let report = posting::verification_report(world);
    report.problems.into_iter().filter(|p| p.contains(FIXTURE_IN_WORK)).collect()
}

#[test]
fn a_strap_drawn_in_the_stock_holds_the_post_by_name() {
    let (world, mut h) = job(16.0);
    bar(&world, &mut h, 100.0, 5.0, 15.0, "Setup1");
    let held = held(&world);
    assert_eq!(held.len(), 1, "{held:?}");
    let line = &held[0];
    assert!(line.contains("fixture 'bar'") && line.contains("the part 'part'") && line.contains("the stock '"), "{line}");
    // #10060: the tag asks first. The review does not end the hold of this clause.
    moved_fixture::confirm(&world, &mut h, "Face1");
    let Err(why) = posting::post_setup_unwritten(&world) else { panic!("the job posts with a strap in the stock") };
    assert!(why.contains(FIXTURE_IN_WORK), "{why}");
}

#[test]
fn a_strap_in_the_stock_allowance_only_names_the_stock() {
    let (world, mut h) = job(23.0);
    // Z 11..21: over the part (top 10), 1 mm in the block (top 12).
    bar(&world, &mut h, 100.0, 11.0, 21.0, "Setup1");
    let held = held(&world);
    assert_eq!(held.len(), 1, "{held:?}");
    assert!(held[0].contains("the stock '") && !held[0].contains("the part '"), "{held:?}");
}

#[test]
fn a_strap_on_the_stock_is_quiet() {
    let (world, mut h) = job(23.0);
    bar(&world, &mut h, 100.0, 12.0, 22.0, "Setup1");
    assert_eq!(problems(&world), Vec::<String>::new());
    assert!(held(&world).is_empty());
}

#[test]
fn bars_of_each_length_through_the_part_are_held() {
    for long in [100.0, 60.0, 40.0, 26.0] {
        let (world, mut h) = job(11.0);
        bar(&world, &mut h, long, 0.0, 10.0, "Setup1");
        let held = held(&world);
        assert!(held.len() == 1 && held[0].contains("the part 'part'"), "{long} mm: {held:?}");
    }
}

#[test]
fn a_bar_under_the_part_is_quiet() {
    let (world, mut h) = job(11.0);
    bar(&world, &mut h, 100.0, -10.0, 0.0, "Setup1");
    assert_eq!(problems(&world), Vec::<String>::new());
}

#[test]
fn a_move_into_the_work_warns_and_lands_at_each_angle() {
    let (world, mut h) = job(16.0);
    bar(&world, &mut h, 100.0, 40.0, 50.0, "Setup1");
    assert!(problems(&world).is_empty());
    for deg in [0.0f64, 17.0, 45.0, 80.0] {
        let rot = quat_from_euler(0.0, 0.0, deg.to_radians());
        let c = MoveFixture::new(&world, "bar", Location { pos: p(0.0, 0.0, -40.0), rot }).expect("a warning is no refusal");
        let w = c.warning().unwrap_or_else(|| panic!("{deg} degrees: no warning")).to_owned();
        assert!(w.contains("'part' would sit inside the fixture 'bar'"), "{w}");
        assert!(w.contains("would sink into the fixture 'bar'"), "{w}");
        h.execute(&world, c);
        assert_eq!(held(&world).len(), 1, "{deg} degrees");
        h.undo(&world);
        assert!(problems(&world).is_empty(), "undo puts the bar back");
    }
    let c = MoveModel::new(&world, "part", at(0.0, 0.0, 40.0)).expect("a warning is no refusal");
    assert!(c.warning().is_some_and(|w| w.contains("fixture 'bar'")), "{:?}", c.warning());
}

#[test]
fn the_block_of_a_later_setup_in_the_same_hold_keeps_its_cuts() {
    // Setup1 cuts the block down to Z 10; the strap of Setup2 lies on that
    // face, inside the block as Setup2 declares it.
    let (world, mut h) = job(10.0);
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, block(&world));
    face_op(&world, &mut h, "Face2", 21.0);
    bar(&world, &mut h, 100.0, 10.0, 20.0, "Setup2");
    assert_eq!(problems(&world), Vec::<String>::new());
    // Nobody compares the strap with what is left, and the gate says so.
    let said = posting::verification_report(&world).not_judged.unwrap_or_default();
    assert!(said.contains("setup 'Setup2': fixture 'bar' against the stock '") && said.contains(CUT_STOCK_WHY), "{said}");
    // The part is material in each setup.
    h.execute(&world, MoveFixture::new(&world, "bar", at(0.0, 0.0, -3.0)).expect("down"));
    let found = problems(&world);
    assert!(found.len() == 1 && found[0].starts_with("setup 'Setup2': ") && found[0].contains("the part 'part'"), "{found:?}");
    assert!(!found[0].contains("the stock '"), "{found:?}");
}

/// Setup2 in the hold of Setup1 with a face pass over the stock, with a
/// block of its own or the copy that a new setup gets.
fn second_setup(world: &World, h: &mut History, own_block: bool) {
    h.execute(world, CreateSetup::new(world, None, Some("Setup1")).expect("Setup2"));
    if own_block {
        h.execute(world, block(world));
    }
    face_op(world, h, "Face2", 23.0);
}

fn suppress(world: &World, h: &mut History, name: &str) {
    h.execute(world, EditOperationParams::with_suppressed(world, name, true).expect("suppress"));
}

#[test]
fn a_strap_of_a_second_setup_in_the_same_hold_is_never_left_out() {
    // Setup1 goes over the stock (Z 23) or cuts it to Z 11, and the strap of
    // Setup2 is 1 or 1.5 mm in the block: refused or named, never silent.
    for (cut_z, z0, own_block) in [(23.0, 11.0, true), (23.0, 11.0, false), (11.0, 10.5, true), (11.0, 10.5, false)] {
        let (world, mut h) = job(cut_z);
        second_setup(&world, &mut h, own_block);
        bar(&world, &mut h, 100.0, z0, z0 + 10.0, "Setup2");
        let report = posting::verification_report(&world);
        let said = report.not_judged.unwrap_or_default();
        assert!(said.contains("fixture 'bar' against the stock '"), "cut {cut_z}, strap {z0}, own block {own_block}: {said}");
        // On the block it touches only, and there is nothing to say.
        h.execute(&world, MoveFixture::new(&world, "bar", at(0.0, 0.0, 12.0 - z0)).expect("up"));
        assert!(judge(&world).not_judged.is_none() && problems(&world).is_empty(), "on the stock: {:?}", judge(&world));
    }
}

#[test]
fn a_block_that_no_operation_of_the_program_cut_is_judged_in_the_second_setup() {
    let stock_only = |world: &World, what: &str| {
        let held = held(world);
        assert!(held.len() == 1 && held[0].starts_with("setup 'Setup2': ") && held[0].contains("the stock '"), "{what}: {held:?}");
        assert!(judge(world).not_judged.is_none(), "{what}");
    };
    // The cut of Setup1 is suppressed: it is not in the program.
    let (world, mut h) = job(10.0);
    second_setup(&world, &mut h, true);
    bar(&world, &mut h, 100.0, 11.0, 21.0, "Setup2");
    assert!(held(&world).is_empty(), "the block is cut");
    suppress(&world, &mut h, "Face1");
    stock_only(&world, "suppressed");
    // Setup1 has a probe operation only.
    let (world, mut h) = job(10.0);
    suppress(&world, &mut h, "Face1");
    let probe = catalog().into_iter().find(|(n, _)| *n == "PRB-0400").map(|(_, t)| t).expect("probe");
    h.execute(&world, AddTool::new(&world, "PRB-0400", probe).expect("add probe"));
    h.execute(&world, CreateOperation::new(&world, "Probe1", "PRB-0400", SrcRef::Stock, touch()).expect("probe op"));
    h.execute(&world, GenerateOperation::new(&world, "Probe1").expect("generate probe"));
    second_setup(&world, &mut h, true);
    bar(&world, &mut h, 100.0, 11.0, 21.0, "Setup2");
    stock_only(&world, "probe");
}

/// One touch on the top of the stock.
fn touch() -> OpParams {
    OpParams::Probe {
        clearance_z: Height::fixed(40.0),
        mode: ProbeMode::Face,
        dir: ProbeDir::ZNeg,
        dir_y: ProbeDir::YPos,
        target: [0.0, 0.0, 12.0],
        radius: 10.0,
        size: [0.0, 0.0],
        approach: 5.0,
        overtravel: 1.0,
        backoff: 1.0,
        fast_feed: 300.0,
        slow_feed: 30.0,
        depth: 3.0,
        inset: 5.0,
        set_wcs: None,
        tolerance: 0.5,
    }
}

#[test]
fn a_setup_with_only_suppressed_operations_is_not_in_the_program() {
    let (world, mut h) = job(23.0);
    second_setup(&world, &mut h, true);
    bar(&world, &mut h, 100.0, 11.0, 21.0, "Setup1");
    assert_eq!(problems(&world).len(), 1);
    suppress(&world, &mut h, "Face1");
    assert_eq!(problems(&world), Vec::<String>::new());
}

/// A bar `d` across and 60 long, turned `deg` about its axis, a round part
/// of `part_d` with 256 sides in it, and chuck `kind` fitted on the bar.
fn chucked(kind: &str, d: f64, part_d: f64, deg: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cylinder(part_d, 60.0, 256)));
    let turn = Location { pos: Point3::ZERO, rot: quat_from_euler(0.0, 0.0, deg.to_radians()) };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: d, height: 60.0 }, turn).expect("bar"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, CreateOperation::new(&world, "Face1", TOOL, SrcRef::Stock, face(70.0)).expect("create"));
    let mut chuck = Accessory::default_of(kind).expect("kind");
    match &mut chuck {
        Accessory::ThreeJawChuck(c) | Accessory::FourJawChuck(c) => c.body_diameter = 400.0,
        Accessory::ColletChuck(c) => (c.nose_diameter, c.body_diameter) = (300.0, 320.0),
        _ => panic!("no chuck"),
    }
    h.execute(&world, InsertAccessory::new(&world, &chuck, Some("Setup1"), AccessoryPlacement::OnStock).expect("fits"));
    (world, h)
}

#[test]
fn a_chuck_that_the_program_closed_on_the_bar_is_quiet() {
    for kind in ["collet_chuck", "three_jaw_chuck", "four_jaw_chuck"] {
        for d in [40.0, 84.0, 120.0, 200.0] {
            for deg in [0.0, 3.0, 5.625] {
                for part_d in [20.0, d] {
                    let (world, _) = chucked(kind, d, part_d, deg);
                    let found = judge(&world);
                    assert!(
                        found.problems.is_empty() && found.not_judged.is_none(),
                        "{kind} on {d} mm, turned {deg}, part {part_d}: {found:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_chuck_closed_into_the_bar_is_held() {
    // 1.2 mm smaller than the bar: past each facet error of a 120 mm bar.
    for kind in ["collet_chuck", "three_jaw_chuck", "four_jaw_chuck"] {
        let (world, mut h) = chucked(kind, 120.0, 20.0, 3.0);
        let (name, e) = camcraft_app::fixture::tagged(&world, Some("Setup1")).into_iter().next().expect("chuck");
        let mut tight = camcraft_app::fixture::def_of(&world, &e).and_then(|d| d.accessory).expect("accessory");
        match &mut tight {
            Accessory::ThreeJawChuck(c) | Accessory::FourJawChuck(c) => c.grip_diameter = 118.8,
            Accessory::ColletChuck(c) => c.collet_bore = 118.8,
            _ => panic!("no chuck"),
        }
        h.execute(&world, SetAccessory::new(&world, &name, tight).expect("closed"));
        let found = problems(&world);
        assert!(found.len() == 1 && found[0].contains("the stock '"), "{kind}: {found:?}");
    }
}

/// #9682: a project that was saved after an import over a chuck keeps the sizes
/// of the chuck. The shape that is drawn is the steel, not those sizes.
#[test]
fn a_shape_in_the_place_of_a_chuck_is_read_as_it_is_drawn() {
    for kind in ["collet_chuck", "three_jaw_chuck", "four_jaw_chuck"] {
        let (world, mut h) = chucked(kind, 120.0, 20.0, 3.0);
        let (name, e) = camcraft_app::fixture::tagged(&world, Some("Setup1")).into_iter().next().expect("chuck");
        let at = camcraft_app::model::transform_of(&world, &e).expect("place").pos;
        // A block round the middle of the bar, in the frame of the chuck.
        let block = |x: f64| cube(p(x - 20.0 - at.x, -20.0 - at.y, 20.0 - at.z), p(x + 20.0 - at.x, 20.0 - at.y, 40.0 - at.z));
        let sizes = |world: &World| camcraft_app::fixture::def_of(world, &e).and_then(|d| d.accessory).is_some();
        camcraft_app::model::set_facets(&world, &e, block(0.0).facets);
        assert!(sizes(&world), "{kind}: the old project still has the sizes");
        let found = problems(&world);
        assert!(found.len() == 1 && found[0].contains(&name) && found[0].contains("the stock '"), "{kind}: {found:?}");
        // The same block beside the bar is clear of it.
        camcraft_app::model::set_facets(&world, &e, block(300.0).facets);
        assert_eq!(problems(&world), Vec::<String>::new(), "{kind}");
        // The import of today reads the same, with the sizes or without them.
        h.execute(&world, camcraft_app::commands::UpdateModel::new(&world, &name, block(0.0)).expect("import"));
        assert_eq!(problems(&world), found, "{kind}");
    }
}

#[test]
fn an_inside_out_bar_on_the_stock_only_touches() {
    let inside_out = |z0: f64| {
        let (world, mut h) = job(23.0);
        let turned = cube(p(-10.0, -10.0, z0), p(10.0, 10.0, z0 + 10.0)).facets.iter().map(|t| Triangle::new(t.a, t.c, t.b)).collect();
        h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(turned)));
        h.execute(&world, TagFixture::new(&world, "bar", Some("Setup1")).expect("tag"));
        problems(&world)
    };
    assert_eq!(inside_out(12.0), Vec::<String>::new());
    assert_eq!(inside_out(11.0).len(), 1);
}

#[test]
fn a_setup_without_operations_between_two_others_ends_the_cuts() {
    // Setup1 cuts, Setup2 turns the part over with a new block and has no
    // operation, Setup3 turns it back with a new block: nobody cut that one.
    let (world, mut h) = job(10.0);
    for (name, before, turn) in [("Setup2", "Setup1", AlignPreset::FlipX), ("Setup3", "Setup2", AlignPreset::AsModelled)] {
        h.execute(&world, CreateSetup::new(&world, None, Some(before)).expect("setup"));
        h.execute(&world, AlignPartToSetup::preset(&world, name, turn).expect("turn"));
        h.execute(&world, block(&world));
        h.execute(&world, SetSetupStockSource::new(&world, name, StockSource::Own).expect("own stock"));
    }
    face_op(&world, &mut h, "Face3", 23.0);
    bar(&world, &mut h, 100.0, 11.0, 21.0, "Setup3");
    let found = judge(&world);
    assert!(found.problems.len() == 1 && found.problems[0].contains("the stock '"), "{found:?}");
}

#[test]
fn a_part_beside_the_block_that_an_operation_machines_is_judged() {
    let (world, mut h) = job(11.0);
    h.execute(&world, ImportModel::from_mesh("second", cube(p(200.0, -10.0, 0.0), p(300.0, 10.0, 10.0))));
    h.execute(&world, ImportModel::from_mesh("far", cube(p(240.0, -50.0, 5.0), p(260.0, 50.0, 15.0))));
    h.execute(&world, TagFixture::new(&world, "far", Some("Setup1")).expect("tag"));
    assert_eq!(problems(&world), Vec::<String>::new(), "a reference body");
    let src = SrcRef::Entity("second".into());
    h.execute(&world, CreateOperation::new(&world, "Face2", TOOL, src, face(16.0)).expect("create"));
    let found = problems(&world);
    assert!(found.len() == 1 && found[0].contains("the part 'second'"), "{found:?}");
}

#[test]
fn an_overlap_that_only_the_import_error_excuses_is_named() {
    let coarse = |z0: f64| {
        let (world, mut h) = job(23.0);
        let mesh = cube(p(-10.0, -50.0, z0), p(10.0, 50.0, z0 + 10.0));
        h.execute(&world, ImportModel::from_mesh("bar", mesh).with_fidelity(Some(1.0)));
        h.execute(&world, TagFixture::new(&world, "bar", Some("Setup1")).expect("tag"));
        judge(&world)
    };
    let within = coarse(11.4);
    assert!(within.problems.is_empty(), "{within:?}");
    assert!(within.not_judged.is_some_and(|s| s.contains("fixture 'bar' against the stock '")));
    assert_eq!(coarse(10.8).problems.len(), 1, "1.2 mm is more than the error");
    let touching = coarse(12.0);
    assert!(touching.problems.is_empty() && touching.not_judged.is_none(), "{touching:?}");
}

/// The known error of an open mesh does not hide that nobody can judge it.
#[test]
fn an_open_mesh_that_overlaps_by_less_than_its_import_error_is_named() {
    let open = |z0: f64| {
        let (world, mut h) = job(23.0);
        let mut f = cube(p(-10.0, -50.0, z0), p(10.0, 50.0, z0 + 10.0)).facets.to_vec();
        f.pop();
        h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(f)).with_fidelity(Some(1.0)));
        h.execute(&world, TagFixture::new(&world, "bar", Some("Setup1")).expect("tag"));
        judge(&world)
    };
    let within = open(11.4);
    assert!(within.problems.is_empty(), "{within:?}");
    assert!(within.not_judged.as_deref().is_some_and(|s| s.contains("fixture 'bar' against the stock '")), "{within:?}");
    let touching = open(12.0);
    assert!(touching.problems.is_empty() && touching.not_judged.is_none(), "{touching:?}");
}

#[test]
fn an_open_sheet_that_lies_on_the_stock_only_touches() {
    // One square facet pair that faces up: no side of it is its own.
    let sheet = |z: f64| {
        let (world, mut h) = job(23.0);
        let (a, b, c, d) = (p(-9.0, -9.0, z), p(9.0, -9.0, z), p(9.0, 9.0, z), p(-9.0, 9.0, z));
        let facets = vec![Triangle::new(a, b, c), Triangle::new(a, c, d)];
        h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(facets)));
        h.execute(&world, TagFixture::new(&world, "bar", Some("Setup1")).expect("tag"));
        problems(&world)
    };
    assert_eq!(sheet(12.0), Vec::<String>::new());
    assert_eq!(sheet(6.0).len(), 1, "6 mm down");
}

#[test]
fn a_new_block_in_a_new_hold_is_judged_whole() {
    let (world, mut h) = job(10.0);
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
    h.execute(&world, block(&world));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::Own).expect("own stock"));
    face_op(&world, &mut h, "Face2", 23.0);
    // The turned part lies at Z 0..10, its block at Z 0..12: the bar is
    // 1 mm in the block and over the part.
    bar(&world, &mut h, 100.0, 11.0, 21.0, "Setup2");
    let found = problems(&world);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("the stock '") && !found[0].contains("the part '"), "{found:?}");
}

#[test]
fn stock_that_a_setup_takes_over_is_left_to_the_carried_clause() {
    let (world, mut h) = job(10.0);
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupRelative::link(&world, "Setup2", "Setup1", [0.0; 3]).expect("same as"));
    face_op(&world, &mut h, "Face2", 21.0);
    bar(&world, &mut h, 100.0, 10.0, 20.0, "Setup2");
    assert_eq!(problems(&world), Vec::<String>::new());
}

#[test]
fn a_fixture_of_a_setup_without_operations_is_not_judged() {
    let (world, mut h) = job(16.0);
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    bar(&world, &mut h, 100.0, 5.0, 15.0, "Setup2");
    assert_eq!(problems(&world), Vec::<String>::new());
}

#[test]
fn a_bar_of_the_same_section_on_the_same_axis_is_held() {
    // The side faces of the two lie in the same planes: no two of them
    // cross. The end faces of the short bar tell.
    let (world, mut h) = job(16.0);
    h.execute(&world, ImportModel::from_mesh("bar", cube(p(-20.0, -10.0, 0.0), p(20.0, 10.0, 10.0))));
    h.execute(&world, TagFixture::new(&world, "bar", Some("Setup1")).expect("tag"));
    let found = problems(&world);
    assert!(found.len() == 1 && found[0].contains("the part 'part'"), "{found:?}");
}

#[test]
fn a_fixture_that_is_no_closed_mesh_is_named_as_not_judged() {
    // A bar without one of its facets: nobody can say what is inside it.
    let open = |z0: f64| {
        let (world, mut h) = job(16.0);
        let mut f = cube(p(-10.0, -50.0, z0), p(10.0, 50.0, z0 + 10.0)).facets.to_vec();
        f.pop();
        h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(f)));
        h.execute(&world, TagFixture::new(&world, "bar", Some("Setup1")).expect("tag"));
        world
    };
    let through = posting::verification_report(&open(5.0)).not_judged.unwrap_or_default();
    assert!(through.contains(NOT_JUDGED) && through.contains("fixture 'bar' against the part 'part'"), "{through}");
    assert!(through.contains("fixture 'bar' against the stock '"), "{through}");
    // On the stock the two boxes only touch: there is nothing to say.
    assert_eq!(judge(&open(12.0)).not_judged, None);
}

#[test]
fn a_reference_body_beside_the_job_is_not_in_the_machine() {
    let (world, mut h) = job(11.0);
    h.execute(&world, ImportModel::from_mesh("other", cube(p(200.0, 0.0, 0.0), p(260.0, 20.0, 10.0))));
    h.execute(&world, ImportModel::from_mesh("far", cube(p(220.0, -40.0, 0.0), p(240.0, 60.0, 10.0))));
    h.execute(&world, TagFixture::new(&world, "far", Some("Setup1")).expect("tag"));
    assert_eq!(problems(&world), Vec::<String>::new());
}
