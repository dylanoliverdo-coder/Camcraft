//! #9984: parallels and a step block in a jaw of a mod vise, on the job of the
//! file above. Each is read by its own steel: the two bars, the steps.
//! Provenance: our own fixtures over plain vise practice.

use super::*;

use camcraft_app::accessory::mesh::cuboid;
use camcraft_app::commands::{InsertFixture, UpdateModel};
use camcraft_app::fixture_library::FixtureEntry;
use camcraft_app::geometry::Mesh;
use camcraft_app::model;

/// The steel of the issue: its middle in X is at 60, clear of the stock.
const AT: f64 = 60.0;

fn bars(spacing: f64) -> Accessory {
    Accessory::Parallels { height: 25.4, thickness: 6.0, length: 50.0, spacing }
}

fn steps() -> Accessory {
    Accessory::StepBlock { steps: 4, rise: 6.0, run: 8.0, width: 50.0 }
}

/// `what` with its frame at `y` from the middle of the stock.
fn put(j: &mut Job, what: &Accessory, y: f64) -> String {
    let at = j.spot(AT, y, 0.0, 0.0);
    j.stand(what, at)
}

/// Rows 1 and 2 of the issue, and the moving jaw. The depth is the way out: the
/// back of the bar is that far behind the face.
#[test]
fn one_bar_in_a_mod_vise_jaw_holds_the_post() {
    for (y, moving, deep) in [(-24.0, false, "10.000 mm"), (-40.0, false, "26.000 mm"), (24.0, true, "10.000 mm")] {
        let mut j = plain();
        let name = put(&mut j, &bars(20.0), y);
        let jaw = if moving { j.moving.clone() } else { j.fixed.clone() };
        j.held(&format!("Y{y}"), &name, &jaw, deep);
        assert!(j.holds()[0].what.starts_with("they stand "), "{:?}", j.holds());
    }
}

/// Steel that is wider than the opening of 60 mm is in the two jaws. A move out of the one goes
/// deeper into the other, so the text asks for steel that fits too. The first pair is the one that
/// the program offers.
#[test]
fn steel_in_the_two_jaws_is_told_to_fit_between_them() {
    let offered = Accessory::Parallels { height: 25.4, thickness: 3.175, length: 152.4, spacing: 101.6 };
    let block = Accessory::Block { length: 50.0, width: 62.0, height: 25.4 };
    for (what, deep, stands) in [(offered, "23.975 mm", "they stand "), (bars(50.0), "1.000 mm", "they stand "), (block, "1.000 mm", "it stands ")] {
        let mut j = plain();
        let name = put(&mut j, &what, 0.0);
        let holds = j.holds();
        assert_eq!(holds.len(), 2, "{what:?}: {holds:?}");
        for jaw in [&j.fixed, &j.moving] {
            let one = holds.iter().find(|f| f.what.contains(jaw.as_str())).expect("a hold for each jaw");
            assert!(one.fixture == name && one.what.starts_with(stands) && one.what.contains(deep), "{one:?}");
            assert!(one.what.contains("in 2 jaws at one time") && one.what.contains("use steel that fits between the jaws"), "{one:?}");
        }
        let why = j.post("Face1", "EM-0600-4FL", face(TALL - 1.0)).expect_err("held");
        assert!(why.contains(deep), "{why}");
    }
}

/// Long steel in the two fixed jaws of two vises side by side: it fits between the jaws of each
/// vise, and one move clears the two. The text names the move, and the job posts after it.
#[test]
fn steel_in_two_jaws_side_by_side_is_told_to_move() {
    let long = 150.0;
    let block = Accessory::Block { length: long, width: 50.0, height: 25.4 };
    let pair = Accessory::Parallels { height: 25.4, thickness: 6.0, length: long, spacing: 20.0 };
    let steps = Accessory::StepBlock { steps: 4, rise: 6.0, run: 8.0, width: long };
    for (what, y, them) in [(block, -15.0, "it"), (pair, -24.0, "them"), (steps, -40.0, "it")] {
        for (out, held) in [(0.0, true), (10.0, false)] {
            let mut j = plain();
            let second = second_fixed_jaw(&mut j);
            // From X35 to X185: clear of the stock, in the jaw that ends at X63.5 and in the next.
            let at = j.spot(110.0, y + out, 0.0, 0.0);
            let name = j.stand(&what, at);
            if !held {
                j.posts("10 mm out of the two jaws");
                continue;
            }
            let holds = j.holds();
            assert_eq!(holds.len(), 2, "{what:?}: {holds:?}");
            for jaw in [&j.fixed, &second] {
                let one = holds.iter().find(|f| f.what.contains(&format!("'{jaw}'"))).expect("a hold for each jaw");
                assert!(one.fixture == name && one.what.contains("10.000 mm"), "{one:?}");
                assert!(one.what.contains(&format!("move {them} clear of each jaw, or ")), "{one:?}");
            }
            assert!(j.post("Face1", "EM-0600-4FL", face(TALL - 1.0)).is_err(), "{what:?}");
        }
    }
}

/// The fixed jaw of a second vise, 130 mm along the jaws from the first one.
pub(super) fn second_fixed_jaw(j: &mut Job) -> String {
    let first = model::find_by_name(&j.world, &j.fixed).expect("the fixed jaw");
    let mut at = model::transform_of(&j.world, &first).expect("its place");
    at.pos.x += 130.0;
    let jaw = pair().0;
    let entry = FixtureEntry {
        name: jaw.base_name(),
        note: None,
        datum: Location::default(),
        facets: jaw.mesh().expect("a jaw"),
        step_source: None,
        profile: None,
    };
    let cmd = InsertFixture::new(&j.world, &entry, j.setup, at).expect("a second jaw").with_mod_jaw(jaw);
    let name = cmd.name().to_owned();
    j.h.execute(&j.world, cmd);
    name
}

/// The usual pair: it fills the opening and touches the two jaws.
#[test]
fn a_pair_that_touches_the_two_jaws_posts() {
    let mut j = plain();
    put(&mut j, &bars(48.0), 0.0);
    j.posts("60 over both bars");
}

/// Row 3 of the issue: more than one step is in the jaw.
#[test]
fn a_step_block_in_a_mod_vise_jaw_holds_the_post() {
    let mut j = plain();
    let (name, jaw) = (put(&mut j, &steps(), -40.0), j.fixed.clone());
    j.held("steps", &name, &jaw, "10.000 mm");
    assert!(j.holds()[0].what.starts_with("it stands "), "{:?}", j.holds());
}

/// The jaw is between the two bars. The box round the pair has it all.
#[test]
fn a_pair_with_the_jaw_between_its_bars_posts() {
    let mut j = plain();
    // The jaw goes from Y-106.2 to Y-30.
    put(&mut j, &bars(80.0), -68.1);
    j.posts("a jaw between the bars");
}

/// A step block with its steps down: the low step is over the insert, and the
/// high one goes 18 mm lower beside it. The box round it is in the insert.
#[test]
fn a_step_block_is_read_by_its_steps() {
    // Half a turn about Y: x and z go the other way, y stays.
    let over = |z: f64| Location { pos: Point3::new(AT, -38.0, z), rot: [0.0, 1.0, 0.0, 0.0] };
    let mut j = plain();
    j.stand(&steps(), over(INSERT + 6.0));
    j.posts("the low step on the insert");
    let mut j = plain();
    let (name, jaw) = (j.stand(&steps(), over(INSERT + 5.0)), j.fixed.clone());
    j.held("1 mm lower", &name, &jaw, "1.000 mm");
}

#[test]
fn a_pair_and_a_step_block_at_a_jaw_post() {
    for (case, what, y) in [("bars, fixed", bars(20.0), -14.0), ("bars, moving", bars(20.0), 14.0), ("steps", steps(), -30.0)] {
        let mut j = plain();
        put(&mut j, &what, y);
        j.posts(case);
    }
}

/// The vise and the pair, both turned by 90 degrees; then the pair alone.
#[test]
fn a_turned_pair_is_held() {
    let mut j = job(true, false, pair());
    let (name, jaw) = (put(&mut j, &bars(20.0), -24.0), j.fixed.clone());
    j.held("both turned", &name, &jaw, "10.000 mm");
    // The bars now go along Y, at X50..56 and X76..82, from Y-60 to Y-10. The
    // first one is in the jaw, which ends at X63.5: 13.5 to that end.
    let mut j = plain();
    let at = j.spot(66.0, -35.0, 0.0, 90.0);
    let (name, jaw) = (j.stand(&bars(20.0), at), j.fixed.clone());
    j.held("across the jaw", &name, &jaw, "13.500 mm");
}

#[test]
fn a_setup_that_takes_over_the_stock_reads_the_pair_and_the_steps() {
    for (what, y) in [(bars(20.0), -24.0), (steps(), -40.0)] {
        let mut j = job(false, true, pair());
        let (name, jaw) = (put(&mut j, &what, y), j.fixed.clone());
        let holds = j.holds();
        assert!(holds.len() == 1 && holds[0].fixture == name && holds[0].setup == "Setup2", "{holds:?}");
        assert!(holds[0].what.contains(&jaw) && holds[0].what.contains("10.000 mm"), "{holds:?}");
        let why = j.post("Face2", "EM-0600-4FL", face(TALL - 1.0)).expect_err("held");
        assert!(why.contains("10.000 mm"), "{why}");
    }
}

/// A shape that is imported over a pair or a step block has the answer of a
/// block: its old sizes hold nothing, and the post says that nothing checked it.
#[test]
fn a_shape_imported_over_a_pair_or_a_step_block_is_said_and_not_held() {
    // In the frame of the steel: one body in the fixed jaw, one clear of it.
    for (low, said) in [(-10.0, true), (15.0, false)] {
        for (what, y, stands) in [(bars(20.0), -40.0, "they stand at "), (steps(), -40.0, "it stands at ")] {
            let mut j = plain();
            let (name, jaw) = (put(&mut j, &what, y), j.fixed.clone());
            let shape = Mesh::from_facets(cuboid(Point3::new(-25.0, low, 0.0), Point3::new(25.0, 20.0, 20.0)));
            j.h.execute(&j.world, UpdateModel::new(&j.world, &name, shape).expect("steel"));
            let all = seat_check::findings(&j.world);
            if said {
                let one = all.len() == 1 && all[0].level == Level::Unchecked && all[0].fixture == name;
                assert!(one && all[0].what.starts_with(stands) && all[0].what.contains(&jaw), "{all:?}");
                let program = j.post("Face1", "EM-0600-4FL", face(TALL - 1.0));
                assert!(program.is_ok(), "{program:?}");
            } else {
                j.posts("a shape clear of the jaw");
            }
        }
    }
}
