//! Steel in a soft jaw that no vise with sizes answers for (#10142): the vise is an imported
//! model, or there is none. On the machine the stop stands against the soft jaw, nearer to the
//! cut than it is drawn, and the drill goes into it.
//! Provenance: our own fixtures over plain vise practice; the first job is that of the issue.

use camcraft_app::accessory::mesh::cuboid;
use camcraft_app::accessory::nest::{Nest, NestShape};
use camcraft_app::commands::{ImportFixture, ImportModel, MoveFixture, UpdateModel};
use camcraft_app::geometry::{Mesh, Triangle};

use super::*;

fn solid(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    cuboid(Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2]))
}

/// The job of the issue: the stock on a block, and beside it two soft jaws with their faces at
/// Y22 and Y-22, on an imported vise or on nothing. The names of the two jaws.
fn beside_the_stock(vise: bool, nest: Option<Nest>) -> (Job, [String; 2]) {
    let mut j = Job::new([130.0, 44.0, 15.0], spot(0.0, 0.0, 8.0, 0.0));
    j.block([40.0, 40.0, 8.0], Location::default());
    if vise {
        let model = ImportModel::from_mesh("Shop vise", Mesh::from_facets(solid([66.0, -100.0, -30.0], [191.0, 100.0, 0.0])));
        j.h.execute(&j.world, ImportFixture::new(&j.world, model, None).expect("import"));
    }
    let jaw = Accessory::SoftJaw { width: 125.0, height: 20.0, thickness: 20.0, spec: JawSpec { nest, ..JawSpec::default() } };
    let jaws = [(22.0, 0.0), (-22.0, 180.0)].map(|(y, deg)| j.insert(&jaw, spot(128.5, y, 0.0, deg)));
    (j, jaws)
}

/// One hold: it names `name`, the soft jaw `jaw` and the depth. The hole at `at` is refused for
/// that. The words themselves are pinned beside the rule (`seat_check_stray_jaw_tests`).
fn held_alone(j: &mut Job, name: &str, deep: f64, jaw: &str, at: (f64, f64), case: &str) {
    let holds = j.holds();
    assert_eq!(holds.len(), 1, "{case}: {holds:?}");
    let text = holds[0].text();
    let (jaw, deep) = (format!("'{jaw}'"), format!("{deep:.3} mm in"));
    assert!([name, &jaw, &deep].iter().all(|w| text.contains(w)) && !holds[0].seats() && holds[0].hang.is_none(), "{case}: {deep}: {holds:?}");
    let why = j.hole(at.0, at.1).expect_err(case);
    assert!(why.contains(&text), "{case}: {why}");
}

/// The jobs of the issue. Drawn in the soft jaw the stop is clear of the drill in the model only.
#[test]
fn a_stop_in_a_soft_jaw_that_no_vise_answers_for_does_not_post() {
    for vise in [true, false] {
        for (side, k) in [(1.0, 0), (-1.0, 1)] {
            for into in [0.5, 11.0] {
                let (mut j, jaws) = beside_the_stock(vise, None);
                let name = stop(&mut j, side, into, 0.0);
                let case = format!("imported vise {vise}, side {side}, {into} in the soft jaw");
                held_alone(&mut j, &name, into, &jaws[k], (NEAR.0, side * NEAR.1), &case);
            }
        }
    }
}

/// Against the soft jaw there is no hold of the seat check, and the drill strikes the stop.
#[test]
fn a_stop_against_that_soft_jaw_is_struck_by_the_drill() {
    for side in [1.0, -1.0] {
        let (mut j, _) = beside_the_stock(true, None);
        stop(&mut j, side, 0.0, 0.0);
        j.strikes((NEAR.0, side * NEAR.1), &format!("side {side}"));
    }
}

/// Between the soft jaws, on top of one, behind one and past its end the stop is no fault.
#[test]
fn a_stop_that_is_clear_of_that_soft_jaw_posts() {
    for (what, x, y, z) in [
        ("between", 75.5, 0.0, 0.0),
        ("a touch", 75.5, 12.01, 0.0),
        ("on the top", 80.0, 32.0, 20.0),
        ("behind", 80.0, 52.0, 0.0),
        ("past the end", 201.0, 32.0, 0.0),
    ] {
        for vise in [true, false] {
            let (mut j, _) = beside_the_stock(vise, None);
            j.block([20.0, 20.0, 20.0], spot(x, y, z, 0.0));
            j.posts(AWAY, &format!("imported vise {vise}, {what}"));
        }
    }
}

/// A pair has one hold. The room between its bars is no steel.
#[test]
fn a_pair_in_that_soft_jaw_has_one_hold() {
    let pair = |spacing: f64| Accessory::Parallels { height: 12.0, thickness: 6.0, length: 40.0, spacing };
    let (mut j, jaws) = beside_the_stock(true, None);
    let name = j.insert(&pair(8.0), spot(86.0, 23.0, 0.0, 0.0));
    held_alone(&mut j, &name, 11.0, &jaws[0], NEAR, "the outer bar");
    let (mut j, _) = beside_the_stock(true, None);
    j.insert(&pair(30.0), spot(120.0, 32.0, 0.0, 0.0));
    j.posts(AWAY, "the jaw between the bars");
}

/// A step block is its steps: the room over a low step is no steel.
#[test]
fn a_step_block_in_that_soft_jaw_is_held() {
    let steps = Accessory::StepBlock { steps: 3, rise: 10.0, run: 10.0, width: 20.0 };
    let (mut j, jaws) = beside_the_stock(true, None);
    // Its low step is at Y17 to Y27.
    let name = j.insert(&steps, spot(80.0, 27.0, 0.0, 180.0));
    held_alone(&mut j, &name, 5.0, &jaws[0], NEAR, "the low step");
    // A built-in vise reads no step block in its soft jaws, so it is held here too.
    let mut j = two_vises(true);
    let name = j.insert(&steps, spot(80.0, 27.0, 0.0, 180.0));
    held_alone(&mut j, &name, 5.0, "Soft jaw", NEAR, "in a built-in vise");
    // The low step is under the jaw, and the next one is against its face.
    let (mut j, _) = beside_the_stock(false, None);
    j.insert(&steps, spot(80.0, 32.0, -10.0, 180.0));
    j.posts(AWAY, "the jaw over the low step");
}

/// The number of the text is the distance to move: before it the stop is held, and after it the
/// job posts. Square, turned and tilted.
#[test]
fn a_move_by_the_stated_distance_lets_the_job_post() {
    let tilt = |axis: usize, deg: f64| quat_from_axis_angle(axis, f64::to_radians(deg));
    // The size, the place, and the way out: along Y to the part, or up.
    for (case, size, pos, rot, way) in [
        ("square", [20.0, 20.0, 20.0], (90.0, 23.0, 0.0), tilt(2, 0.0), (0.0, -1.0, 0.0)),
        ("low in it from over the top", [20.0, 20.0, 20.0], (90.0, 32.0, 17.0), tilt(2, 0.0), (0.0, 0.0, 1.0)),
        ("a corner of a turned one", [20.0, 20.0, 20.0], (90.0, 12.0, 0.0), tilt(2, 45.0), (0.0, -1.0, 0.0)),
        ("an edge of a tilted one", [20.0, 20.0, 20.0], (90.0, 16.0, 3.0), tilt(0, 20.0), (0.0, -1.0, 0.0)),
    ] {
        let (mut j, _) = beside_the_stock(true, None);
        let at = |far: f64| Location { pos: Point3::new(pos.0 + way.0 * far, pos.1 + way.1 * far, pos.2 + way.2 * far), rot };
        let name = j.block(size, at(0.0));
        let holds = j.holds();
        assert_eq!(holds.len(), 1, "{case}: {holds:?}");
        let deep: f64 = holds[0].what.split(' ').find_map(|w| w.parse().ok()).expect("a number");
        assert!(deep > 1.0, "{case}: {holds:?}");
        j.h.execute(&j.world, MoveFixture::new(&j.world, &name, at(deep - 0.1)).expect("move"));
        assert_eq!(j.holds().len(), 1, "{case}: 0.1 mm less than {deep}: {:?}", j.holds());
        j.h.execute(&j.world, MoveFixture::new(&j.world, &name, at(deep)).expect("move"));
        j.posts(AWAY, case);
    }
}

/// A soft jaw with a round nest that is cut through: a stop in the nest is in no steel, also
/// where the box round it reaches past the wall. In the wall it is held.
#[test]
fn a_nest_is_no_steel() {
    // A bore of 40 at the face of the jaw, over X108.5 to X148.5: at X128.5 it goes in to Y42.
    let nest = |depth: f64| Nest { shape: NestShape::Circle { diameter: 40.0, centre: [0.0, 0.0] }, depth, clearance: 0.0 };
    for (what, depth, x, y, z, held) in [
        ("in the nest", 20.0, 128.5, 29.0, 0.0, false),
        ("in the corner of the nest", 20.0, 142.0, 29.0, 0.0, true),
        ("on the floor of the nest", 10.0, 128.5, 29.0, 10.0, false),
        ("under the floor of the nest", 10.0, 128.5, 29.0, 0.0, true),
        ("beside the nest", 20.0, 170.0, 29.0, 0.0, true),
    ] {
        let (mut j, _) = beside_the_stock(true, Some(nest(depth)));
        let name = j.block([10.0, 20.0, 8.0], spot(x, y, z, 0.0));
        if held {
            let holds = j.holds();
            assert!(holds.len() == 1 && holds[0].text().contains(&name), "{what}: {holds:?}");
            assert!(j.hole(AWAY.0, AWAY.1).is_err(), "{what}");
        } else {
            j.posts(AWAY, what);
        }
    }
}

/// A built-in vise with the soft jaws between its jaws, beside the imported one: it answers for
/// them, and there is one hold, on that vise.
#[test]
fn a_vise_with_sizes_names_the_stop_alone() {
    let mut j = two_vises(true);
    let model = ImportModel::from_mesh("Shop vise", Mesh::from_facets(solid([300.0, -100.0, -30.0], [425.0, 100.0, 0.0])));
    j.h.execute(&j.world, ImportFixture::new(&j.world, model, None).expect("import"));
    let name = stop(&mut j, 1.0, 11.0, 0.0);
    j.does_not_post(&name, 11.0, "the soft jaw '", NEAR, "beside an imported vise");
}

/// With an imported shape over it, the sizes of a stop or of a soft jaw say nothing of its steel.
#[test]
fn an_imported_shape_is_not_read_by_its_old_sizes() {
    for over_the_jaw in [false, true] {
        let (mut j, jaws) = beside_the_stock(true, None);
        let name = stop(&mut j, 1.0, 11.0, 0.0);
        assert_eq!(j.holds().len(), 1);
        // The part of the stop that is clear of the jaw, or the part of the jaw behind the stop.
        let (what, shape) = if over_the_jaw {
            (&jaws[0], solid([-62.5, 12.0, 0.0], [62.5, 20.0, 20.0]))
        } else {
            (&name, solid([-10.0, -10.0, 0.0], [10.0, -2.0, 20.0]))
        };
        let cmd = UpdateModel::new(&j.world, what, Mesh::from_facets(shape)).expect("update");
        j.h.execute(&j.world, cmd);
        assert!(j.holds().is_empty(), "the shape of the jaw {over_the_jaw}: {:?}", j.holds());
    }
}

/// In a setup that takes over the stock of the one before, and in a document with no stock.
#[test]
fn the_stock_does_not_change_the_answer() {
    for into in [0.0, 11.0] {
        let world = new_world();
        let mut h = History::default();
        h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
        h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carried"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("Setup1"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 44.0, dz: 15.0 }, Location::default()).expect("stock"));
        let carried = Job { world, h, low: 0.0, top: 15.0, empty: String::new(), setup: Some("Setup2") };
        let none = Job { world: new_world(), h: History::default(), low: 0.0, top: 0.0, empty: String::new(), setup: None };
        for (case, mut j) in [("carried", carried), ("no stock", none)] {
            j.block([40.0, 40.0, 8.0], spot(0.0, 0.0, -8.0, 0.0));
            let jaw = Accessory::SoftJaw { width: 125.0, height: 20.0, thickness: 20.0, spec: JawSpec::default() };
            j.insert(&jaw, spot(128.5, 22.0, 0.0, 0.0));
            let name = stop(&mut j, 1.0, into, 0.0);
            let holds: Vec<Finding> = j.holds();
            if into == 0.0 {
                assert!(holds.is_empty(), "{case}: {holds:?}");
            } else {
                assert!(holds.len() == 1 && holds[0].text().contains(&name) && holds[0].setup == j.setup.unwrap_or_default(), "{case}: {holds:?}");
            }
        }
    }
}
