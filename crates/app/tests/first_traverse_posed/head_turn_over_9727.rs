//! #9727: a tilted start at or over the clearance height, on a machine whose head
//! tilts. The post then writes no X/Y block of its own (`xyFirst`): the tool goes up to
//! the Z of the start, and one rapid crosses X and Y and turns the head. Where the tool
//! is while it leans is not known, so its lowest point has to be over the stock and the
//! fixtures. The slots start at the high end of their plane: local (0, 10), to (0, -10).
//! The two reviews of #9905 found the first jobs of [`UNDER`]: 1.48 to 1.50 mm and 0.47
//! to 0.59 mm deep from X4 Y32.5.
//!
//! Provenance: the jobs of the reviews, our own synthetic block; no vendor material.
//!
//! Gate map (#9727): covers app::operation (first_traverse_head).

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{History, SelectPost, SetPostScriptOptions};
use camcraft_app::geometry::Point3;
use camcraft_app::post::options::OptionValue;
use camcraft_app::schema::PostRef;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

use super::head_turn_9727::{JOB, Job, cleared, held_in, run, world_of};

/// A slot from the high end of a chamfer plane on the front edge of the block.
const HIGH: Job<'static> = Job { origin: 40.0, clearance: 43.0, tilt: (30.0, 0.0), at: Some((0.0, -20.0)), slot: Some((0.0, 10.0)), ..JOB };

/// The tilt, the clearance and the cutter of a turn that goes under the top of the block.
const UNDER: [(f64, f64, f64); 5] = [(45.0, 43.0, 40.0), (30.0, 43.0, 63.0), (20.0, 43.0, 63.0), (30.0, 43.0, 40.0), (30.0, 50.0, 63.0)];

fn under((a, clearance, tool_d): (f64, f64, f64)) -> Job<'static> {
    Job { clearance, tilt: (a, 0.0), tool_d, ..HIGH }
}

/// Selects a post that writes this order; the job has the first one. Doosan turns no
/// rotary without its brake codes.
fn select(world: &World, name: &str) {
    if name == JOB.post {
        return;
    }
    let post = PostRef::Named(name.into());
    let mut h = History::default();
    h.execute(world, SelectPost::new(world, post.clone()).expect("post"));
    if name == "Doosan DNM" {
        let brake = [("rotaryBrake".to_owned(), OptionValue::Bool(true))].into();
        h.execute(world, SetPostScriptOptions::for_post(world, &post, brake).expect("option"));
    }
}

fn is_turn(w: &Warning, of_fixture: bool) -> bool {
    matches!(w, Warning::HeadTurnHit { at: 0, fixture, .. } if *fixture == of_fixture)
}

#[test]
fn a_turn_that_crosses_x_and_y_under_the_top_is_held() {
    for row in UNDER {
        let job = under(row);
        let world = world_of(&job);
        for post in ["Fanuc", "Doosan DNM"] {
            select(&world, post);
            let held = held_in(&world);
            assert!(matches!(held[..], [ref w] if is_turn(w, false)), "{row:?} {post}: {held:?}");
            posting::post_setup_unwritten(&world).expect_err("the program must not post");
        }
        cleared(&job, &held_in(&world));
    }
}

/// The start is 0.0001 mm under the clearance height. The post reads the records in whole
/// micrometres, so for it the start is on that height, and it writes one block that crosses
/// X and Y and turns the head. A review of #9905 measured this job 4.28 mm deep.
#[test]
fn a_start_that_rounds_to_the_clearance_is_read_as_the_post_writes_it() {
    let job = Job { slot: Some((0.0, 4.142)), ..under((45.0, 50.0, 63.0)) };
    let world = world_of(&job);
    let op = model::find_by_name(&world, "P").expect("op");
    let start = model::toolpath_of(&world, &op).expect("path").path.moves[0].to.z;
    assert!(start < 50.0 && start > 50.0 - 0.0005, "{start}");
    for post in ["Fanuc", "Doosan DNM"] {
        select(&world, post);
        let held = held_in(&world);
        assert!(matches!(held[..], [ref w] if is_turn(w, false)), "{post}: {held:?}");
        posting::post_setup_unwritten(&world).expect_err("the program must not post");
    }
    cleared(&job, &held_in(&world));
}

/// The other side of that limit: 0.002 mm under the clearance height, the post crosses X
/// and Y upright in a block of its own and turns the head after it. The job has air, and a
/// window of 0.004 mm held it (a review of #9905).
#[test]
fn a_start_just_under_the_clearance_crosses_upright_and_posts() {
    let job = Job { slot: Some((0.0, 4.139)), ..under((45.0, 50.0, 63.0)) };
    let world = world_of(&job);
    let op = model::find_by_name(&world, "P").expect("op");
    let start = model::toolpath_of(&world, &op).expect("path").path.moves[0].to.z;
    assert!(start < 50.0 - 0.001 && start > 50.0 - 0.004, "{start}");
    for post in ["Fanuc", "Doosan DNM"] {
        select(&world, post);
        let held = held_in(&world);
        assert!(held.is_empty(), "{post}: {held:?}");
        let program = posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("{post}: {e}")).program;
        let first = program.lines().find(|l| l.contains('X')).expect("the first X");
        assert!(!first.contains("A45."), "{post}: {first}");
    }
}

/// The lowest point of a small cutter stays over the top, and the program is as before:
/// one block has X, Y, Z and the turn, and no block before it has X or Y.
#[test]
fn a_turn_that_crosses_x_and_y_over_the_top_posts() {
    let world = world_of(&HIGH);
    for post in ["Fanuc", "Doosan DNM"] {
        select(&world, post);
        let held = held_in(&world);
        assert!(held.is_empty(), "{post}: {held:?}");
        let program = posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("{post}: {e}")).program;
        let from = program.find("G43.4").expect("tool centre point control");
        let first = program[from..].lines().find(|l| l.contains('X')).expect("the first X");
        assert!(["X0.", "Y-12.84", "Z47.598", "A30."].iter().all(|w| first.contains(w)), "{post}: {first}");
    }
}

/// A clamp far from the start is under the clearance height, and over the low side of the
/// leaning cutter: 49.33 less 5.0 mm.
#[test]
fn a_far_clamp_over_the_low_side_of_the_leaning_tool_is_held() {
    let clamp = |top: f64| Some((Point3::new(100.0, 100.0, 0.0), Point3::new(110.0, 110.0, top)));
    let job = Job { clearance: 45.0, tool_d: 20.0, ..HIGH };
    let (held, _) = run(&Job { clamp: clamp(44.0), ..job });
    assert!(held.is_empty(), "{held:?}");
    let high = Job { clamp: clamp(44.7), ..job };
    let (held, posted) = run(&high);
    assert!(matches!(held[..], [ref w] if is_turn(w, true)), "{held:?}");
    posted.expect_err("the program must not post");
    cleared(&high, &held);
}

/// What holds the job when the first move of its path is changed.
fn held_with_first(job: &Job<'_>, change: impl FnOnce(&mut Toolpath)) -> Vec<Warning> {
    let world = world_of(job);
    let op = model::find_by_name(&world, "P").expect("op");
    let cached = model::toolpath_of(&world, &op).expect("path");
    let mut path = cached.path;
    change(&mut path);
    op.entity_view(&world).set(camcraft_app::schema::Toolpath::new(path, cached.warnings));
    held_in(&world)
}

/// A post writes only the end of a move. A first rapid that goes down ends under the
/// clearance height, and the head turns on the way to that end.
#[test]
fn the_turn_goes_to_the_end_of_the_first_rapid() {
    let job = Job { origin: 40.0, clearance: 55.0, ..JOB };
    assert_eq!(held_with_first(&job, |_| ()), []);
    // 15 mm off the face is clear, and 3 mm is not.
    let near = held_with_first(&job, |p| p.moves[0].to.y = -23.0);
    assert!(near.iter().any(|w| is_turn(w, false)), "{near:?}");
}

/// The post turns the head in the feed where a path opens with one. The law does not read
/// that turn. No kind makes such a path.
#[test]
fn a_path_that_opens_with_a_feed_is_held() {
    let job = Job { origin: 40.0, clearance: 55.0, ..JOB };
    let held = held_with_first(&job, |p| p.moves[0].kind = MoveKind::Feed);
    assert!(held.iter().any(|w| matches!(w, Warning::HeadTurnHit { fixture: false, clear_mm: None, .. })), "{held:?}");
}
