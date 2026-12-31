//! #9412: Setup2 takes the uncut round bar of Setup1, and the operation is on the
//! stock. The checks read the box of the bar's mesh of 32 sides. With a side of the
//! mesh on top the bar is higher than that box: 0.24 mm on 100 mm, 0.72 mm on
//! 300 mm. A rapid down to R in that metal, and a hop there, posted.
//!
//! Provenance: our own synthetic fixtures; no vendor material.
//!
//! Gate map (#9412): covers app::operation (job, round_top), sim::verify
//! (round_bar), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{ActivateSetup, AddTool, CreateOperation, CreateSetup, GenerateOperation, History, SetSetupStockSource, SetStock};
use camcraft_app::cl::MoveKind;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, quat_from_axis_angle, quat_mul};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use flecs_ecs::prelude::World;

use super::low_hop_beside_9001::{catalog_tool, drill, long_mill, slot};

/// The turn of the bar about its own axis, in degrees: a corner of the mesh on
/// top, or the middle of a side there.
const TURNS: [f64; 2] = [0.0, 5.625];
const LENGTH: f64 = 120.0;

/// Why the program is refused, at generation or at the post; `None`: it posts.
type Refusal = Option<String>;

fn add(w: &World, h: &mut History, name: &str, tool: &str, params: OpParams) -> Refusal {
    h.execute(w, CreateOperation::new(w, name, tool, SrcRef::Stock, params).expect("create"));
    match GenerateOperation::new(w, name) {
        Ok(c) => {
            h.execute(w, c);
            None
        }
        Err(e) => Some(format!("{e:?}")),
    }
}

/// Setup1 with `shape` at `at`, and Setup2 that takes it. `cut`: Setup1 has a slot
/// 4 mm deep under Z `cut`, across the bar near its end.
fn bench(shape: StockShape, at: Location, cut: Option<f64>) -> (World, History) {
    let w = camcraft_app::world::new_world();
    let mut h = History::default();
    let thin = Tool { diameter: 6.0, flute_len: 30.0, shank_d: 6.0, shank_len: 30.0, holder_d: 6.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    h.execute(&w, AddTool::new(&w, "Drill", thin).expect("tool"));
    h.execute(&w, AddTool::new(&w, "Mill", long_mill()).expect("tool"));
    h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("Setup1"));
    h.execute(&w, SetStock::new(&w, shape, at).expect("stock"));
    if let Some(top) = cut {
        let mut params = slot(0.0, 6.0);
        if let OpParams::Slot { a, b, clearance_z, top_z, bottom_z, .. } = &mut params {
            (*a, *b) = (Point2::new(-8.0, 50.0), Point2::new(8.0, 50.0));
            (*clearance_z, *top_z, *bottom_z) = (Height::fixed(top + 25.0), Height::fixed(top), Height::fixed(top - 4.0));
        }
        assert_eq!(add(&w, &mut h, "Slot1", "Mill", params), None);
    }
    h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
    h.execute(&w, ActivateSetup::new(&w, Some("Setup2")).expect("activate"));
    (w, h)
}

/// A bar that lies along Y on Z0, so its true top is at Z `dia`.
fn lying(dia: f64, turn: f64) -> (StockShape, Location) {
    let lay = quat_from_axis_angle(0, -std::f64::consts::FRAC_PI_2);
    let rot = quat_mul(lay, quat_from_axis_angle(2, turn.to_radians()));
    (StockShape::Cylinder { diameter: dia, height: LENGTH }, Location { pos: Point3::new(0.0, -LENGTH / 2.0, dia / 2.0), rot })
}

/// 6 mm holes in Setup2 with R at `r_plane`, 10 mm deep, and Clearance at `clearance`.
fn holes(w: &World, h: &mut History, at: &[(f64, f64)], r_plane: f64, clearance: f64) -> Refusal {
    let mut params = drill(0.0, r_plane, 3.0);
    if let OpParams::Drill { holes, clearance_z, retract_z, top_z, .. } = &mut params {
        let one = holes[0];
        *holes = at.iter().map(|&(x, y)| camcraft_app::drilling::Hole { xy: Point2::new(x, y), entry_z: r_plane, floor_z: r_plane - 10.0, ..one }).collect();
        (*clearance_z, *retract_z, *top_z) = (Height::fixed(clearance), Some(Height::fixed(r_plane)), Height::fixed(r_plane));
    }
    add(w, h, "Drill1", "Drill", params).or_else(|| posting::post_setup_unwritten(w).err().map(|e| format!("{e:?}")))
}

const ON_TOP: [(f64, f64); 2] = [(0.0, -30.0), (0.0, 30.0)];

/// The rows of the issue, also for a bar that Setup1 did cut.
#[test]
fn a_rapid_under_the_true_top_of_a_carried_bar_does_not_post() {
    for dia in [100.0, 300.0] {
        for turn in TURNS {
            for cut in [None, Some(dia)] {
                for (under, held) in [(1.0, true), (0.7, true), (0.4, true), (0.1, true), (0.02, true), (-0.05, false)] {
                    let (shape, at) = lying(dia, turn);
                    let (w, mut h) = bench(shape, at, cut);
                    let refusal = holes(&w, &mut h, &ON_TOP, dia - under, dia + 20.0);
                    assert_eq!(refusal.is_some(), held, "{dia} mm turned {turn}, cut {cut:?}, R {under} mm under the top: {refusal:?}");
                    // Where Setup1 did not cut, generate refuses it, with the true top.
                    let named = format!("stock top Z {dia:.3}");
                    assert!(!held || cut.is_some() || refusal.as_ref().is_some_and(|r| r.contains(&named)), "{named}: {refusal:?}");
                }
            }
        }
    }
}

/// The top of a box and of an upright round is exact: the verdicts stay.
#[test]
fn a_flat_top_that_is_carried_keeps_its_verdicts() {
    for shape in [StockShape::Box { dx: 80.0, dy: 100.0, dz: 30.0 }, StockShape::Cylinder { diameter: 100.0, height: 30.0 }] {
        for (under, held) in [(0.02, true), (0.0, false)] {
            let at = Location { pos: Point3::ZERO, rot: quat_from_axis_angle(2, TURNS[1].to_radians()) };
            let (w, mut h) = bench(shape.clone(), at, None);
            let refusal = holes(&w, &mut h, &ON_TOP, 30.0 - under, 50.0);
            assert_eq!(refusal.is_some(), held, "{shape:?}, R {under} mm under the top: {refusal:?}");
        }
    }
}

/// The limit that the decision file names (#9709): the box of the bar has one top, so a
/// hole beside the crest is held at the true top too, also where it is clear. The metal
/// under a 6 mm drill at X27 ends at Z298.07. A repair of #9709 changes this row.
#[test]
fn a_hole_beside_the_crest_is_held_at_the_true_top() {
    for turn in TURNS {
        for (r_plane, held) in [(299.5, true), (300.05, false)] {
            let (shape, at) = lying(300.0, turn);
            let (w, mut h) = bench(shape, at, None);
            let refusal = holes(&w, &mut h, &[(27.0, 30.0)], r_plane, 320.0);
            assert_eq!(refusal.is_some(), held, "turned {turn}, R {r_plane}: {refusal:?}");
            assert!(!held || refusal.as_ref().is_some_and(|r| r.contains("stock top Z 300.000")), "turned {turn}: {refusal:?}");
        }
    }
}

/// The paths read the same box as the checks: a Face on the bar goes out past the true
/// round and starts its levels at the true top, for each turn of the mesh.
#[test]
fn a_face_on_a_carried_bar_cuts_out_to_the_true_round() {
    for turn in TURNS {
        let (shape, at) = lying(100.0, turn);
        let (w, mut h) = bench(shape, at, None);
        let face = OpParams::Face {
            floor_stock: 0.0,
            holes: Default::default(),
            blend_turns: false,
            blend_radius: None,
            tilt: None,
            stepover: 3.0,
            clearance_z: Height::fixed(120.0),
            cut_z: Height::fixed(98.0),
            top_z: None,
            stepdown: Some(0.5),
            feed: 1200.0,
            plunge_feed: 300.0,
            climb: true,
            picks: Default::default(),
        };
        assert_eq!(add(&w, &mut h, "Face1", "Mill", face), None, "turned {turn}");
        let tp = model::toolpath_of(&w, &model::find_by_name(&w, "Face1").expect("op")).expect("path");
        let level = |m: &&camcraft_app::cl::Move| m.kind != MoveKind::Rapid && (m.to.z - m.from.z).abs() < 1e-9;
        let first = tp.path.moves.iter().filter(level).map(|m| m.to.z).fold(f64::NEG_INFINITY, f64::max);
        let out = tp.path.moves.iter().filter(level).map(|m| m.to.x.abs()).fold(0.0, f64::max);
        // The mill is 6 mm wide: its center goes one radius past the round.
        assert!((first - 99.5).abs() < 1e-6, "turned {turn}: the first level is at Z{first}");
        assert!((out - 53.0).abs() < 1e-6, "turned {turn}: the rows end at X{out}");
    }
}
