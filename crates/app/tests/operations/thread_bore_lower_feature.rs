//! #10101: a through-hole Thread mill's break-through into a second feature
//! below the threaded hole's exit must not be acquitted by the threaded hole's
//! wall grant.
//!
//! Gate map (M4.4): covers sim::verify (thread_bore, warning), app::operation (thread_rims, kept_rejudge, stamp), app::posting.
//! Lane shape (M4.4): runs in seconds.
//! Provenance: clean-room test fixture constructed with `solid_part` primitives.

use crate::common::solid_part::{cap, circle, rect, walls};

use camcraft_app::cl::ThreadHand;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef, ThreadInsert, status_of};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::thread_mill::thread_mill;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::world::new_world;

const C: (f64, f64) = (20.0, 20.0);
const N: usize = 96;
const TOP: f64 = 20.0;
const EXIT_Z: f64 = 12.0;

/// Ear (`14..26`, z `12..20`) with hole `ear_r`, optionally over a lower plate
/// (`0..40`, z `0..12`) with concentric hole `plate_r`.
fn ear_mesh(ear_r: f64, plate_r: Option<f64>) -> Mesh {
    let ear = rect(14.0, 14.0, 26.0, 26.0);
    let ear_hole = circle(C, ear_r, N);
    let mut f: Vec<Triangle> = Vec::new();
    walls(&ear, EXIT_Z, TOP, true, &mut f);
    cap(&ear, Some(&ear_hole[..]), TOP, true, &mut f);
    walls(&ear_hole, EXIT_Z, TOP, false, &mut f);
    cap(&ear, Some(&ear_hole[..]), EXIT_Z, false, &mut f);
    if let Some(pr) = plate_r {
        let plate = rect(0.0, 0.0, 40.0, 40.0);
        let plate_hole = circle(C, pr, N);
        walls(&plate, 0.0, EXIT_Z, true, &mut f);
        cap(&plate, Some(&plate_hole[..]), EXIT_Z, true, &mut f);
        walls(&plate_hole, 0.0, EXIT_Z, false, &mut f);
        cap(&plate, Some(&plate_hole[..]), 0.0, false, &mut f);
    }
    Mesh::from_facets(f)
}

/// Single continuous block z `0..20` with one straight through hole of `radius`.
fn straight_hole_mesh(radius: f64) -> Mesh {
    let block = rect(0.0, 0.0, 40.0, 40.0);
    let hole = circle(C, radius, N);
    let mut f: Vec<Triangle> = Vec::new();
    walls(&block, 0.0, TOP, true, &mut f);
    cap(&block, Some(&hole[..]), TOP, true, &mut f);
    walls(&hole, 0.0, TOP, false, &mut f);
    cap(&block, Some(&hole[..]), 0.0, false, &mut f);
    Mesh::from_facets(f)
}

/// Two-ring straight hole meshed with an interior horizontal vertex seam at Z12.
fn two_ring_straight_hole_mesh(radius: f64) -> Mesh {
    let block = rect(0.0, 0.0, 40.0, 40.0);
    let hole = circle(C, radius, N);
    let mut f: Vec<Triangle> = Vec::new();
    walls(&block, 0.0, TOP, true, &mut f);
    cap(&block, Some(&hole[..]), TOP, true, &mut f);
    walls(&hole, EXIT_Z, TOP, false, &mut f);
    walls(&hole, 0.0, EXIT_Z, false, &mut f);
    cap(&block, Some(&hole[..]), 0.0, false, &mut f);
    Mesh::from_facets(f)
}

fn tap_drill(diameter: f64) -> Tool {
    let mut d = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog drill");
    d.diameter = diameter;
    d.shank_d = diameter;
    d.flute_len = 30.0;
    d.shank_len = 30.0;
    d
}

fn run_job(
    part: Mesh,
    drill_r: f64,
    drill_floor: f64,
    thread_through: bool,
    break_through: Option<f64>,
    insert: Option<ThreadInsert>,
) -> Vec<String> {
    run_job_at(part, drill_r, drill_floor, EXIT_Z, thread_through, break_through, None, insert)
}

#[allow(clippy::too_many_arguments)]
fn run_job_at(
    part: Mesh,
    drill_r: f64,
    drill_floor: f64,
    thread_floor: f64,
    thread_through: bool,
    break_through: Option<f64>,
    bottom_z: Option<Height>,
    insert: Option<ThreadInsert>,
) -> Vec<String> {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", part));
    let loc = Location { pos: Point3::new(C.0, C.1, -4.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 44.0, dy: 44.0, dz: 24.0 }, loc).expect("stock"));
    h.execute(&world, AddTool::new(&world, "DRILL", tap_drill(drill_r * 2.0)).expect("drill"));
    let mut tm = thread_mill(1.8, 0.75, 0.4, 0.5);
    tm.shank_d = 1.0;
    h.execute(&world, AddTool::new(&world, "TM", tm).expect("thread mill"));

    let drill_params = OpParams::Drill {
        break_through: Some(1.5),
        break_through_from: Default::default(),
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(TOP + 2.0),
        bottom_z: None,
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell: 0.0,
        feed: 130.0,
        plunge_feed: 100.0,
        holes: vec![Hole { xy: Point2::new(C.0, C.1), radius: drill_r, entry_z: TOP, floor_z: drill_floor, through: true, stepped: false }],
        cross: Vec::new(),
        picks: Default::default(),
        deep_peck: None,
    };
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DRILL", SrcRef::Entity("part".into()), drill_params).expect("drill op"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("gen drill"));

    let thread_params = OpParams::Thread {
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(TOP),
        bottom_z,
        infeed: 0.1,
        feed: 300.0,
        plunge_feed: 120.0,
        climb: true,
        holes: vec![Hole { xy: Point2::new(C.0, C.1), radius: drill_r, entry_z: TOP, floor_z: thread_floor, through: thread_through, stepped: false }],
        pitch: Some(0.5),
        hand: ThreadHand::Right,
        external: false,
        passes: Default::default(),
        break_through,
        insert,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Thread1", "TM", SrcRef::Entity("part".into()), thread_params).expect("thread op"));
    if let Some(d) = model::find_by_name(&world, "Drill1")
        && status_of(&world, &d) == camcraft_app::operation::OpStatus::Stale
    {
        h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("regen drill"));
    }
    h.execute(&world, GenerateOperation::new(&world, "Thread1").expect("gen thread"));
    let mut problems = posting::verification_gate(&world);
    if let Some(e) = model::find_by_name(&world, "Thread1")
        && let Some(tp) = model::toolpath_of(&world, &e)
    {
        for w in tp.warnings.iter().filter(|w| w.blocks_post()) {
            problems.push(w.to_string());
        }
    }
    problems
}

const M3_STI: ThreadInsert = ThreadInsert { nominal_diameter: 3.0, pitch: 0.5 };

#[test]
fn break_through_into_lower_plate_hole_is_refused_and_names_break_through() {
    let cases = [
        ("M3 STI (r1.5648) + plate D3.2", ear_mesh(1.5, Some(1.6)), 1.5648, Some(M3_STI)),
        ("M3 STI + plate D3.2", ear_mesh(1.5, Some(1.6)), 1.5, Some(M3_STI)),
        ("M3 STI + plate D3.07", ear_mesh(1.5, Some(1.535)), 1.5, Some(M3_STI)),
        ("M3 STI (r1.5648) + plate D3.0", ear_mesh(1.5, Some(1.5)), 1.5648, Some(M3_STI)),
        ("ordinary M3 + plate D2.6", ear_mesh(1.25, Some(1.3)), 1.25, None),
    ];
    for (label, mesh, drill_r, insert) in cases {
        let gate = run_job(mesh, drill_r, EXIT_Z, true, None, insert);
        assert!(!gate.is_empty(), "{label}: break-through into lower plate hole must refuse to post");
        let joined = gate.join("\n");
        assert!(
            joined.contains("set Break-through to 0"),
            "{label}: refusal must say 'set Break-through to 0': {gate:?}",
        );
        assert!(!joined.contains("lower or clear"), "{label}: old phrasing kept: {gate:?}");
    }
    // Point 4(b): floor_z 0.2 mm below real step Z12 still refuses the lower plate.
    for (label, drill_r, plate_r) in [("D3.2 r1.5648", 1.5648, 1.6), ("D3.2", 1.5, 1.6), ("D3.07", 1.5, 1.535), ("D3.0 r1.5648", 1.5648, 1.5)] {
        let gate = run_job_at(ear_mesh(1.5, Some(plate_r)), drill_r, EXIT_Z, 11.8, true, None, None, Some(M3_STI));
        assert!(!gate.is_empty(), "4b ({label}): lower plate under floor_z=11.8 must refuse");
        assert!(gate.join("\n").contains("set Break-through to 0"), "4b ({label}): {gate:?}");
    }
    // Point 2: stating Bottom leaves plain Warning::Gouge instead of break-through wording.
    let stated_bottom = run_job_at(ear_mesh(1.5, Some(1.6)), 1.5, EXIT_Z, EXIT_Z, true, None, Some(Height::fixed(11.0)), Some(M3_STI));
    assert!(!stated_bottom.is_empty(), "stated bottom into plate must still refuse");
    assert!(!stated_bottom.join("\n").contains("through-hole break-through"), "stated bottom must stay plain gouge: {stated_bottom:?}");
}

#[test]
fn ear_alone_straight_hole_zero_break_through_blind_and_wide_plate_stay_clean() {
    let clean_cases = [
        ("ear alone", ear_mesh(1.5, None), 1.5, EXIT_Z, true, None, Some(M3_STI)),
        ("straight M3 STI hole below floor", straight_hole_mesh(1.5), 1.5, 0.0, true, None, Some(M3_STI)),
        ("straight ordinary M3 hole below floor", straight_hole_mesh(1.25), 1.25, 0.0, true, None, None),
        ("two-ring straight M3 STI (r1.5648) hole at Z12", two_ring_straight_hole_mesh(1.5), 1.5648, 0.0, true, None, Some(M3_STI)),
        ("two-ring straight M3 STI hole at Z12", two_ring_straight_hole_mesh(1.5), 1.5, 0.0, true, None, Some(M3_STI)),
        ("two-ring straight ordinary M3 hole at Z12", two_ring_straight_hole_mesh(1.25), 1.25, 0.0, true, None, None),
        ("break-through 0 over plate D3.2", ear_mesh(1.5, Some(1.6)), 1.5, EXIT_Z, true, Some(0.0), Some(M3_STI)),
        ("through false over plate D3.2", ear_mesh(1.5, Some(1.6)), 1.5, EXIT_Z, false, None, Some(M3_STI)),
        ("plate hole wider than STI major (D3.8)", ear_mesh(1.5, Some(1.9)), 1.5, EXIT_Z, true, None, Some(M3_STI)),
        ("plate hole wider than ordinary M3 major (D3.2)", ear_mesh(1.25, Some(1.6)), 1.25, EXIT_Z, true, None, None),
    ];
    for (label, mesh, drill_r, drill_floor, through, bt, insert) in clean_cases {
        let gate = run_job(mesh, drill_r, drill_floor, through, bt, insert);
        assert_eq!(gate, Vec::<String>::new(), "{label}: must stay clean");
    }
}
