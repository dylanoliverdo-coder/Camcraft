//! #9351: a stock that went through a tilted turn stands to its highest edge,
//! and each law that must not see less stock than there is reads it so.
//! Gate map: covers app::operation::carried_stock, app::operation::standing_top,
//! app::rest and sim::stock_sim::carry_cover.
//! Provenance: our own blocks, our own numbers.

use super::own_block_in_standing_stock::{drill, face, generate, low_tops, post};
use super::own_block_way::{beside, carried, first, hold, job};
use super::standing_stock_gaps::next;
use super::{CreateOperation, CreateSetup, Height, History, OpParams, SrcRef, add_tool, box_stock, model, new_world};
use camcraft_app::commands::{ActivateSetup, AlignPartToSetup, ImportModel, SetSetupStockSource};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::setup_stock::{StockSource, effective, incoming};
use camcraft_app::stock::StockShape;
use flecs_ecs::prelude::World;

/// The part turns about its middle, Z25.
const MIDDLE: f64 = 25.0;

/// The highest point of the block of 60 x 60 from Z0 to `high`, turned by `a`
/// about X and then by `b` about Y.
fn top_of(high: f64, [a, b]: [f64; 2]) -> f64 {
    let ((sa, ca), (sb, cb)) = (a.to_radians().sin_cos(), b.to_radians().sin_cos());
    let up = [-sb, cb * sa, cb * ca];
    let z = if up[2] >= 0.0 { high - MIDDLE } else { -MIDDLE };
    MIDDLE + 30.0 * (up[0].abs() + up[1].abs()) + z * up[2]
}

/// The job of the issue: a block of 60 faced to 58, and Setup2 turned.
fn turned(angles: [f64; 2]) -> (World, History) {
    let faced = ("Face1".to_owned(), "EM-1200-2FL", face(Height::fixed(85.0), 58.0));
    after(vec![faced], angles)
}

/// Setup1 cuts a block of 60 with `first`, and Setup2 takes that stock turned.
fn after(first: Vec<(String, &'static str, OpParams)>, [a, b]: [f64; 2]) -> (World, History) {
    let (world, mut h) = (new_world(), History::default());
    add_tool(&world, &mut h, "EM-1200-2FL");
    add_tool(&world, &mut h, "DR-0400");
    add_tool(&world, &mut h, "BN-1000");
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 50.0))));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    box_stock(&world, &mut h, 60.0, 60.0, 60.0);
    for (name, tool, params) in first {
        h.execute(&world, CreateOperation::new(&world, &name, tool, SrcRef::Stock, params).expect("the first setup"));
        generate(&world, &mut h, &name);
    }
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [a, b, 0.0]).expect("turn"));
    if effective(&world, "Setup2") != Some(StockSource::FromPrevious) {
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
    }
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    (world, h)
}

/// A Face of the model in Setup2 that starts at `clearance` and cuts 0.5 mm
/// under it, so that the first rapid alone is in question.
fn faced(angles: [f64; 2], clearance: f64) -> World {
    then_faced(turned(angles), clearance)
}

fn then_faced((world, mut h): (World, History), clearance: f64) -> World {
    let src = SrcRef::Entity("part".into());
    h.execute(&world, CreateOperation::new(&world, "Face2", "EM-1200-2FL", src, face(Height::fixed(clearance), clearance - 0.5)).expect("face"));
    generate(&world, &mut h, "Face2");
    world
}

/// Each start is 0.05 mm inside the stock. The display keeps the exact read,
/// which is under the edge: this is what the laws read before. A law reads less
/// than 1 mm over the edge. In the last two rows it reads the edge of the uncut
/// block of 60: a skim of less than a cell reads as not cut (#9336). In the first
/// two that edge is the finding of #9330 alone, so it is not right there.
#[test]
fn a_start_under_the_highest_edge_of_a_tilted_stock_does_not_post() {
    let mut bad = Vec::new();
    for (angles, skim) in [([30.0, 0.0], false), ([45.0, 0.0], false), ([60.0, 0.0], true), ([35.0, 48.0], true)] {
        let real = top_of(58.0, angles);
        let world = faced(angles, real - 0.05);
        let shown = incoming(&world, "Setup2").expect("the simulation").max[2];
        assert!(shown < real - 0.05 && shown > real - 0.9, "{angles:?}: the simulation shows {shown}, the edge is at {real}");
        let (tops, uncut) = (low_tops(&world, "Face2"), top_of(60.0, angles));
        let right = |t: &f64| if skim { (t - uncut).abs() < 1e-6 } else { (real..real + 1.0).contains(t) };
        if tops.is_empty() || !tops.iter().all(right) {
            bad.push(format!("{angles:?}: the edge is at {real}, the law has {tops:?}"));
        }
        match post(&world) {
            Ok(_) => bad.push(format!("{angles:?}: posts")),
            Err(why) if why.contains("Face2") && why.contains("comes from an unknown X/Y") => {}
            Err(why) => bad.push(format!("{angles:?}: held, but not for its first rapid: {why}")),
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The row of the issue by its number.
#[test]
fn the_edge_of_the_issue_is_at_68_58() {
    assert!((top_of(58.0, [30.0, 0.0]) - 68.5788).abs() < 1e-4);
    assert!((top_of(58.0, [45.0, 0.0]) - 69.5477).abs() < 1e-4);
    assert!((top_of(58.0, [60.0, 0.0]) - 67.4808).abs() < 1e-4);
}

/// The controls: a quarter turn is read as before, to the number, and a start
/// over the block that no tool has cut is free after a tilted turn.
#[test]
fn a_quarter_turn_and_a_start_over_the_uncut_block_are_as_before() {
    let quarter = faced([90.0, 0.0], 54.95);
    assert!(low_tops(&quarter, "Face2").iter().all(|t| (t - 55.0).abs() < 1e-6));
    assert!(post(&quarter).is_err(), "0.05 mm inside the stock");
    for angles in [[30.0, 0.0], [35.0, 48.0]] {
        let over = faced(angles, top_of(60.0, angles) + 0.01);
        assert_eq!(low_tops(&over, "Face2"), Vec::<f64>::new(), "{angles:?}");
    }
}

/// Setup3 clamps its own block in the hold of the tilted Setup2: the stock that
/// stands round it is the tilted one.
#[test]
fn an_own_block_beside_a_tilted_stock_reads_its_highest_edge() {
    for (over, held) in [(-0.05, true), (1.0, false)] {
        let (world, mut h) = turned([30.0, 0.0]);
        next(&world, &mut h, "Setup2", "Setup3", StockSource::Own);
        box_stock(&world, &mut h, 40.0, 40.0, 15.0);
        let start = top_of(58.0, [30.0, 0.0]) + over;
        h.execute(&world, CreateOperation::new(&world, "Drill3", "DR-0400", SrcRef::Stock, drill(start - 15.0, 15.0)).expect("drill"));
        generate(&world, &mut h, "Drill3");
        let tops = low_tops(&world, "Drill3");
        assert_eq!(!tops.is_empty(), held, "a start at {start}: {tops:?}");
    }
}

/// Setup3 has a block from a model, and the simulation refuses that clip. The
/// path of Setup3 is then judged against the stock on its way through Setup2.
#[test]
fn a_tilted_stock_on_the_way_to_a_block_from_a_model_is_read_to_its_edge() {
    let from_model = StockShape::FromModel { source: "casting".into() };
    let unused = StockShape::Box { dx: 60.0, dy: 60.0, dz: 60.0 };
    let below = super::own_block_path::face(45.0, 13.0, None);
    let turn = [30.0, 0.0, 0.0];
    let mut third = hold(from_model, vec![("Face2", below)]);
    third.turn = turn;
    let world = job(vec![first(), carried(turn, unused, Vec::new()), third]);
    let held = beside(&world);
    assert!(held.len() == 1 && held[0].contains("Face2: move 1 rapids"), "{held:?}");
    let said: f64 = held[0].split("leaves standing to Z").nth(1).and_then(|s| s.split(' ').next()).and_then(|s| s.parse().ok()).expect("a height");
    // The part turns about the middle of the casting, Z7. The top face goes down
    // from its edge at 30 degrees, to the side where the path starts.
    let (s, c) = 30.0_f64.to_radians().sin_cos();
    let (edge_y, edge_z) = (30.0 * c - 51.0 * s, 7.0 + 30.0 * s + 51.0 * c);
    let path = model::toolpath_of(&world, &model::find_by_name(&world, "Face2").expect("the face")).expect("a path");
    let m = &path.path.moves[1];
    let radius = 2.0;
    let real = edge_z - (edge_y - m.from.y.max(m.to.y) - radius) * s / c;
    assert!(m.from.y.max(m.to.y) + radius < edge_y, "the path is on that side: {m:?}");
    assert!((real - 1e-3..real + 1.5).contains(&said), "the law reads {said}, and {real} stands under the cutter");
}

/// One pass of the ball of 10 mm along X at `y`, with its tip at Z56. It starts
/// and ends in air.
fn ball_pass(y: f64) -> OpParams {
    OpParams::Slot {
        links: camcraft_app::links::Links::PLANAR, a: Point2::new(-40.0, y), b: Point2::new(40.0, y), width: 10.0, stock_to_leave: 0.0,
        clearance_z: Height::fixed(85.0), retract_z: None, top_z: Height::fixed(60.0), bottom_z: Height::fixed(56.0),
        stepdown: 4.0, stepover: 2.0, feed: 800.0, plunge_feed: 200.0, climb: true, entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0, blend_turns: false, blend_radius: None, tilt: None, extend_start: 0.0, extend_end: 0.0, floor_radius: 5.0,
        picks: Default::default(),
    }
}

/// Setup1 cuts the whole top with a ball, 7 mm from pass to pass. Between two
/// passes stands a ridge with flanks of 45 degrees and no level top. The passes
/// move in steps inside one cell, so that the ridge stands at each place between
/// two centre lines. A first rapid inside the ridge does not post, and the finding
/// has the top of the ridge. 1.2 mm over the ridge that read is free, and only the
/// law of #9330 holds the start: after a tilted turn it judges the uncut block. A
/// start over that block posts.
fn ridge_rows(deg: f64) {
    const PITCH: f64 = 7.0;
    let ridge = 61.0 - (25.0 - PITCH * PITCH / 4.0).sqrt();
    let (s, c) = deg.to_radians().sin_cos();
    let mut bad = Vec::new();
    for shift in [0.0, 0.2, 0.4, 0.6] {
        let first = || (0..9).map(|i| (format!("Slot{i}"), "BN-1000", ball_pass(PITCH * f64::from(i - 4) + shift))).collect();
        // The highest ridge after the turn: the last one on the side that goes up.
        let y = PITCH * 3.5 + shift;
        let real = MIDDLE + y * s + (ridge - MIDDLE) * c;
        let uncut = top_of(60.0, [deg, 0.0]);
        assert!(uncut > real + 1.3, "the uncut block at {uncut} and the ridge at {real} are two tops");
        let (on_ridge, on_block) = (real..real + 1.2, uncut - 1e-6..uncut + 1e-6);
        // The start, and the top that its finding has.
        for (start, top) in [(real - 0.02, Some(&on_ridge)), (real - 0.2, Some(&on_ridge)), (real + 1.2, Some(&on_block)), (uncut + 0.01, None)] {
            let world = then_faced(after(first(), [deg, 0.0]), start);
            let (tops, got) = (low_tops(&world, "Face2"), post(&world).map(|_| "posts"));
            let right = top.map_or(tops.is_empty(), |r| !tops.is_empty() && tops.iter().all(|t| r.contains(t)));
            if !right || got.is_ok() != top.is_none() {
                bad.push(format!("X {deg}, moved by {shift}: a start at {start}, the ridge at {real}, the block at {uncut}: {tops:?}, {got:?}"));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn a_start_inside_a_ridge_at_1_degree_does_not_post() {
    ridge_rows(1.0);
}

#[test]
fn a_start_inside_a_ridge_at_5_degrees_does_not_post() {
    ridge_rows(5.0);
}
