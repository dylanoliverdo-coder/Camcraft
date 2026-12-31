//! #9330: a first rapid at the exact height of the stock that a setup takes from
//! the one before it, where no setup in the chain has a block of its own.
//! Gate map: covers app::operation::carried_top, app::operation::on_standing_top and app::operation::standing_top.
//! Provenance: our own blocks, our own numbers.

use super::own_block_in_standing_stock::{Job, drill, face, generate, held_at, low_tops, post};
use super::standing_stock_gaps::{next, no_cut};
use super::{CreateOperation, CreateSetup, Height, History, OpParams, SrcRef, add_tool, box_stock, new_world};
use camcraft_app::commands::{ActivateSetup, AlignPartToSetup, DeleteOperation, ImportModel, SetSetupStockSource, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::operation::Tilt;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use flecs_ecs::prelude::World;

const BLOCK: StockShape = StockShape::Box { dx: 60.0, dy: 60.0, dz: 60.0 };

/// Setup1: a block of 60 x 60 x 60 with one drilled hole, and a face to 58 when
/// `faced`. Setup2 takes what Setup1 leaves, and is active. The part is 50 high.
fn carried(faced: bool) -> (World, History) {
    carried_from(BLOCK, faced.then_some(58.0))
}

/// The same with another stock in Setup1, 60 high, and the height of its face.
fn carried_from(stock: StockShape, faced: Option<f64>) -> (World, History) {
    let (world, mut h) = (new_world(), History::default());
    add_tool(&world, &mut h, "EM-0400-2FL");
    add_tool(&world, &mut h, "DR-0400");
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 50.0))));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("the stock of Setup1"));
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-0400", SrcRef::Stock, drill(10.0, 60.0)).expect("drill"));
    generate(&world, &mut h, "Drill1");
    if let Some(z) = faced {
        face_in(&world, &mut h, "Face1", SrcRef::Stock, face(Height::fixed(85.0), z));
    }
    next(&world, &mut h, "Setup1", "Setup2", StockSource::FromPrevious);
    (world, h)
}

fn face_in(world: &World, h: &mut History, name: &str, src: SrcRef, params: OpParams) {
    h.execute(world, CreateOperation::new(world, name, "EM-0400-2FL", src, params).expect("face"));
    generate(world, h, name);
}

fn part() -> SrcRef {
    SrcRef::Entity("part".into())
}

/// The table of the issue: the top is at 60 and nothing cut it. The rounded
/// number can go under it, and 0.01 over it can not.
#[test]
fn a_start_on_the_carried_stock_does_not_post() {
    for (z, held) in [(60.0, true), (60.001, true), (60.01, false)] {
        let (world, mut h) = carried(false);
        face_in(&world, &mut h, "Face2", SrcRef::Stock, face(Height::fixed(z), 59.0));
        if held {
            held_at(&world, "Face2", 60.0).unwrap_or_else(|why| panic!("clearance {z}: {why}"));
        } else {
            assert_eq!(low_tops(&world, "Face2"), Vec::<f64>::new(), "clearance {z}");
            post(&world).unwrap_or_else(|why| panic!("clearance {z}: {why}"));
        }
    }
}

/// Setup1 is faced to 58. The top is the one that the cut left, for a model and
/// for the stock as the source: a start at the old top of 60 is clear.
#[test]
fn a_faced_carried_stock_is_read_at_the_top_that_the_cut_left() {
    let rows = [(part(), 58.0, true), (part(), 58.001, true), (part(), 58.01, false), (part(), 60.0, false), (SrcRef::Stock, 60.0, false)];
    for (src, z, held) in rows {
        let (world, mut h) = carried(true);
        let what = format!("{src:?}, clearance {z}");
        face_in(&world, &mut h, "Face2", src, face(Height::fixed(z), 49.0));
        let tops = low_tops(&world, "Face2");
        assert_eq!(tops.len(), usize::from(held), "{what}: {tops:?}");
        assert!(tops.iter().all(|t| (t - 58.0).abs() < 1e-6), "{what}: {tops:?}");
    }
}

/// The stock of 19.5 stands in Setup2, whose own block is 25 high. Setup3 takes
/// that block: the carried stock is read as well as the lower one that stands.
#[test]
fn a_carried_block_over_the_standing_stock_is_read_too() {
    for (z, held) in [(25.0, true), (25.01, false)] {
        let (world, mut h) = Job { first: [60.0, 60.0, 20.0], face: 19.5, own: [40.0, 40.0, 25.0], over: 0.0 }.setups();
        next(&world, &mut h, "Setup2", "Setup3", StockSource::FromPrevious);
        face_in(&world, &mut h, "Face3", SrcRef::Stock, face(Height::fixed(z), 24.0));
        let expected = if held { vec![25.0] } else { Vec::new() };
        assert_eq!(low_tops(&world, "Face3"), expected, "clearance {z}");
    }
}

/// Setup1 only probes its block, so the rest chain does not stop there, and the
/// block stands in Setup2 as it is. With no operation in Setup1 the program
/// starts in Setup2: that is a job with one setup.
#[test]
fn a_carried_block_that_the_program_only_probes_is_held() {
    for (probed, z, held) in [(true, 60.0, true), (true, 60.01, false), (false, 60.0, false)] {
        let (world, mut h) = no_cut(60.0, probed);
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("from the setup before"));
        face_in(&world, &mut h, "Face2", SrcRef::Stock, face(Height::fixed(z), 59.0));
        let expected = if held { vec![60.0] } else { Vec::new() };
        assert_eq!(low_tops(&world, "Face2"), expected, "probed {probed}, clearance {z}");
    }
}

/// Setup2 declares a block of 65 over the carried stock of 60. A start on its
/// top is on the setup's own block, which is judged as before.
#[test]
fn a_start_on_a_declared_block_over_the_carried_stock_is_judged_as_before() {
    let (world, mut h) = carried(false);
    box_stock(&world, &mut h, 60.0, 60.0, 65.0);
    face_in(&world, &mut h, "Face2", SrcRef::Stock, face(Height::fixed(65.0), 64.0));
    assert_eq!(low_tops(&world, "Face2"), Vec::<f64>::new());
}

/// The top that a low start names, then a start on it and a step over it.
fn held_on_its_top(what: &str, tops: impl Fn(f64) -> Vec<f64>, low: f64) {
    let top = *tops(low).first().unwrap_or_else(|| panic!("{what}: nothing is held at {low}"));
    let on = tops(top);
    assert!(on.len() == 1 && (on[0] - top).abs() < 1e-6, "{what}: on the top of {top}: {on:?}");
    assert_eq!(tops(top + 0.01), Vec::<f64>::new(), "{what}: a step over {top}");
}

/// Setup2 holds the part upside down: the stock goes with it.
#[test]
fn a_start_on_a_carried_stock_that_is_turned_over_is_held() {
    let tops = |z: f64| {
        let (world, mut h) = carried(false);
        h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
        face_in(&world, &mut h, "Face2", SrcRef::Stock, face(Height::fixed(z), z.min(49.0) - 1.0));
        low_tops(&world, "Face2")
    };
    held_on_its_top("turned over", tops, 45.0);
}

/// A 3+2 plane reads the carried stock along its own tool axis.
#[test]
fn a_tilted_plane_on_the_carried_stock_is_held() {
    let tops = |z: f64| {
        let (world, mut h) = carried(false);
        let mut p = face(Height::fixed(z), 40.0);
        let OpParams::Face { tilt, .. } = &mut p else { panic!("a face") };
        *tilt = Some(Tilt { basis_version: 1, a_deg: 15.0, b_deg: 0.0, origin: [0.0; 3] });
        face_in(&world, &mut h, "Face2", SrcRef::Stock, p);
        low_tops(&world, "Face2")
    };
    held_on_its_top("a tilted plane", tops, 50.0);
}

/// The part is turned by `angles` about the middle of the part (Z25), and Setup2
/// faces `src` from the clearance `z`: the first-traverse tops, and the world.
fn turned(faced: bool, angles: [f64; 3], src: &SrcRef, z: f64) -> (Vec<f64>, World) {
    let (world, mut h) = carried(faced);
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", angles).expect("turn"));
    face_in(&world, &mut h, "Face2", src.clone(), face(Height::fixed(z), 40.0));
    (low_tops(&world, "Face2"), world)
}

/// The top of the block after a turn about X, when its own top is at `high`: the
/// corner at Y30 goes round the middle of the part at Z25.
fn top_about_x(deg: f64, high: f64) -> f64 {
    let (s, c) = deg.to_radians().sin_cos();
    25.0 + 30.0 * s + (high - 25.0) * c
}

/// After a tilted turn an edge of the stock stands over the cells of the body.
/// Its exact top is held, for the stock and for a model as the source, and a step
/// over it is free.
#[test]
fn a_start_on_a_carried_stock_after_a_tilted_turn_is_held() {
    for (src, deg) in [(SrcRef::Stock, 30.0), (part(), 30.0), (part(), 45.0)] {
        let top = top_about_x(deg, 60.0);
        for (over, held) in [(0.0, true), (0.001, true), (0.01, false)] {
            let what = format!("{src:?}, {deg} degrees, {over} over {top}");
            let (tops, world) = turned(false, [deg, 0.0, 0.0], &src, top + over);
            assert_eq!(tops.len(), usize::from(held), "{what}: {tops:?}");
            assert!(tops.iter().all(|t| (t - top).abs() < 1e-6), "{what}: {tops:?}");
            assert!(!held || post(&world).is_err(), "{what}: posts");
        }
    }
}

/// #9351: the body of a stock that was faced to 58 reads low after the turn, and a
/// start just inside the real stock was free. The uncut top holds it.
#[test]
fn a_start_inside_a_faced_stock_after_a_tilted_turn_is_held() {
    let z = top_about_x(30.0, 58.0) - 0.005;
    let (tops, world) = turned(true, [30.0, 0.0, 0.0], &part(), z);
    assert_eq!(tops.len(), 1, "{tops:?}");
    assert!(post(&world).is_err(), "a start inside the stock posts");
}

/// A square of 32 across its corners, 10 high: the corners are at X-16, X16, Y-16
/// and Y16.
fn on_its_corner() -> Mesh {
    let ring = [(16.0, 0.0), (0.0, 16.0), (-16.0, 0.0), (0.0, -16.0)];
    let at = |i: usize, z: f64| Point3::new(ring[i % 4].0, ring[i % 4].1, z);
    let mut facets = Vec::new();
    for i in 0..4 {
        facets.push(Triangle::new(at(i, 0.0), at(i + 1, 0.0), at(i + 1, 10.0)));
        facets.push(Triangle::new(at(i, 0.0), at(i + 1, 10.0), at(i, 10.0)));
    }
    for (a, b, c) in [(0, 1, 2), (0, 2, 3)] {
        facets.push(Triangle::new(at(a, 10.0), at(b, 10.0), at(c, 10.0)));
        facets.push(Triangle::new(at(a, 0.0), at(c, 0.0), at(b, 0.0)));
    }
    Mesh::from_facets(facets)
}

fn contour_through() -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0, stock_to_leave: 0.0, clearance_z: Height::fixed(30.0), retract_z: Height::fixed(15.0),
        top_z: Height::fixed(10.0), bottom_z: Height::fixed(0.0), stepdown: 5.0, feed: 800.0, plunge_feed: 200.0, climb: true,
        side: camcraft_app::machining2d::Side::Auto, lead: camcraft_app::machining2d::Lead::None, tolerance: 0.01,
        tab_count: 0, tab_width: 0.0, tab_height: 0.0, entry: camcraft_app::machining3d::Entry3D::Plunge, helix_radius: 1.0,
        blend_turns: false, blend_radius: None, links: camcraft_app::links::Links::PLANAR, tilt: None,
        chain_overrides: Vec::new(), finish: None, finish_feed: None, picks: Default::default(),
    }
}

/// Setup1 cuts the walls of a square that stands on its corner. After a quarter
/// turn that corner is the top. It is a line between two rays of the body, which
/// reads lower. The corner is 16 from the middle of the part (Z5): at Z21. The mill
/// of 12 leaves nothing of the corners of the block, which are as high. The block is
/// 33 wide: 44 cells of 0.75, so no ray goes through the corner.
#[test]
fn a_corner_that_a_cut_left_is_the_top_after_a_quarter_turn() {
    for (over, held) in [(-0.01, true), (0.0, true), (0.001, true), (0.01, false)] {
        let (world, mut h) = (new_world(), History::default());
        add_tool(&world, &mut h, "EM-1200-2FL");
        h.execute(&world, ImportModel::from_mesh("part", on_its_corner()));
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
        box_stock(&world, &mut h, 33.0, 32.0, 10.0);
        h.execute(&world, CreateOperation::new(&world, "Contour1", "EM-1200-2FL", part(), contour_through()).expect("a contour"));
        generate(&world, &mut h, "Contour1");
        next(&world, &mut h, "Setup1", "Setup2", StockSource::FromPrevious);
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [90.0, 0.0, 0.0]).expect("on its side"));
        let face2 = face(Height::fixed(21.0 + over), 20.0);
        h.execute(&world, CreateOperation::new(&world, "Face2", "EM-1200-2FL", part(), face2).expect("a face"));
        generate(&world, &mut h, "Face2");
        let tops = low_tops(&world, "Face2");
        assert_eq!(tops.len(), usize::from(held), "{over} over the corner: {tops:?}");
        assert!(tops.iter().all(|t| (t - 21.0).abs() < 1e-6), "{over} over the corner: {tops:?}");
        assert!(!held || post(&world).is_err(), "{over} over the corner: posts");
    }
}

/// A casting of 40 x 40 with a ridge along Y at X0, 60 high. The ridge has a flat
/// 0.2 wide, which is less than a cell. Its sides go down to Z30.
fn ridge() -> Mesh {
    let ring = [(-20.0, 0.0), (20.0, 0.0), (20.0, 30.0), (0.1, 60.0), (-0.1, 60.0), (-20.0, 30.0)];
    let at = |i: usize, y: f64| Point3::new(ring[i % 6].0, y, ring[i % 6].1);
    let mut facets = Vec::new();
    for i in 0..6 {
        facets.push(Triangle::new(at(i, -20.0), at(i + 1, -20.0), at(i + 1, 20.0)));
        facets.push(Triangle::new(at(i, -20.0), at(i + 1, 20.0), at(i, 20.0)));
    }
    for i in 1..5 {
        facets.push(Triangle::new(at(0, -20.0), at(i + 1, -20.0), at(i, -20.0)));
        facets.push(Triangle::new(at(0, 20.0), at(i, 20.0), at(i + 1, 20.0)));
    }
    Mesh::from_facets(facets)
}

/// A raw stock with a slope up, in a job that turns nothing: the flat of the ridge
/// stands between two rays of the body, which reads 0.038 lower. The rim of #9336 does not
/// move a top that has a level facet. Only the shape of the stock says it, so the
/// uncut block is judged.
#[test]
fn a_ridge_of_a_casting_that_no_setup_turns_is_read_uncut() {
    for (z, held) in [(59.97, true), (60.0, true), (60.001, true), (60.01, false)] {
        let (world, mut h) = (new_world(), History::default());
        add_tool(&world, &mut h, "EM-1200-2FL");
        add_tool(&world, &mut h, "DR-0400");
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, 25.0))));
        h.execute(&world, ImportModel::from_mesh("casting", ridge()));
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
        let casting = StockShape::FromModel { source: "casting".into() };
        h.execute(&world, SetStock::new(&world, casting, Default::default()).expect("the casting"));
        h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-0400", SrcRef::Stock, drill(10.0, 60.0)).expect("drill"));
        generate(&world, &mut h, "Drill1");
        next(&world, &mut h, "Setup1", "Setup2", StockSource::FromPrevious);
        h.execute(&world, CreateOperation::new(&world, "Face2", "EM-1200-2FL", part(), face(Height::fixed(z), 26.0)).expect("a face"));
        generate(&world, &mut h, "Face2");
        let tops = low_tops(&world, "Face2");
        assert_eq!(tops.len(), usize::from(held), "clearance {z}: {tops:?}");
        assert!(tops.iter().all(|t| (t - 60.0).abs() < 1e-6), "clearance {z}: {tops:?}");
    }
}

/// A round bar on its side: its highest line is between two cells. On its end the
/// top is flat, and the cut of Setup1 counts.
#[test]
fn a_round_carried_stock_is_read_uncut_only_on_its_side() {
    let round = || StockShape::Cylinder { diameter: 60.0, height: 60.0 };
    for (over, held) in [(0.0, true), (0.001, true), (0.01, false)] {
        let (world, mut h) = carried(false);
        // A large tool has large cells: the reading is 0.0023 under the bar. The
        // small drill of Setup1 goes out for it.
        add_tool(&world, &mut h, "EM-1200-2FL");
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [90.0, 0.0, 0.0]).expect("on its side"));
        // The stock that Setup2 shows is a copy, and a round one is not turned on
        // its side. So Setup1 gets the bar after the turn.
        h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("Setup1"));
        h.execute(&world, DeleteOperation::new(&world, "Drill1").expect("delete the drill"));
        h.execute(&world, SetStock::new(&world, round(), Default::default()).expect("a round bar"));
        h.execute(&world, CreateOperation::new(&world, "Face1", "EM-1200-2FL", SrcRef::Stock, face(Height::fixed(85.0), 60.0)).expect("a face"));
        generate(&world, &mut h, "Face1");
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("Setup2"));
        h.execute(&world, CreateOperation::new(&world, "Face2", "EM-1200-2FL", part(), face(Height::fixed(55.0 + over), 40.0)).expect("a face"));
        generate(&world, &mut h, "Face2");
        let tops = low_tops(&world, "Face2");
        assert_eq!(tops.len(), usize::from(held), "on its side, {over} over the top: {tops:?}");
    }
    for (z, held) in [(58.0, true), (58.01, false), (60.0, false)] {
        let (world, mut h) = carried_from(round(), Some(58.0));
        face_in(&world, &mut h, "Face2", part(), face(Height::fixed(z), 49.0));
        let tops = low_tops(&world, "Face2");
        assert_eq!(tops.len(), usize::from(held), "on its end, clearance {z}: {tops:?}");
    }
}
