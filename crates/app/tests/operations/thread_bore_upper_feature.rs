//! #10167: an internal Thread mill's flute (long or short) cutting an upper
//! feature above the threaded hole's entry (`top`), and a slow-cone transition
//! to a wider feature wall, must not be acquitted by the threaded bore's wall
//! grant.
//!
//! Gate map (M4.4): covers sim::verify (thread_bore, thread_opening, warning), app::operation (thread_rims, kept_rejudge), app::posting.
//! Lane shape (M4.4): runs in seconds.
//! Provenance: clean-room test fixture constructed with `solid_part` primitives.

use crate::common::solid_part::{cap, circle, rect, walls};

use camcraft_app::cl::ThreadHand;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, SrcRef, ThreadInsert, status_of};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::thread_mill::thread_mill;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::world::new_world;

const C: (f64, f64) = (20.0, 20.0);
const N: usize = 96;
const EAR_LO: f64 = 12.0;
const ENTRY_Z: f64 = 20.0;
const M3_STI: ThreadInsert = ThreadInsert { nominal_diameter: 3.0, pitch: 0.5 };

fn ring_band(r0: f64, z0: f64, r1: f64, z1: f64, outward: bool, out: &mut Vec<Triangle>) {
    let a = circle(C, r0, N);
    let b = circle(C, r1, N);
    let sign = if outward { 1.0 } else { -1.0 };
    let push = |out: &mut Vec<Triangle>, p0: Point3, p1: Point3, p2: Point3, want: Point3| {
        let n = (p1 - p0).cross(p2 - p0);
        out.push(if n.dot(want) >= 0.0 { Triangle::new(p0, p1, p2) } else { Triangle::new(p0, p2, p1) });
    };
    for i in 0..N {
        let j = (i + 1) % N;
        let p00 = Point3::new(a[i].0, a[i].1, z0);
        let p10 = Point3::new(a[j].0, a[j].1, z0);
        let p01 = Point3::new(b[i].0, b[i].1, z1);
        let p11 = Point3::new(b[j].0, b[j].1, z1);
        let mid_x = (a[i].0 + a[j].0) * 0.5 - C.0;
        let mid_y = (a[i].1 + a[j].1) * 0.5 - C.1;
        let want = Point3::new(sign * mid_x, sign * mid_y, 0.0);
        push(out, p00, p10, p11, want);
        push(out, p00, p11, p01, want);
    }
}

/// Ear (`14..26`, z `12..20`) with hole `ear_r`, optionally with an upper plate
/// (`0..40`, z `upper_z0..upper_z1`) carrying concentric hole `upper_r`.
fn ear_with_upper_mesh(ear_r: f64, upper: Option<(f64, f64, f64)>) -> Mesh {
    let ear = rect(14.0, 14.0, 26.0, 26.0);
    let ear_hole = circle(C, ear_r, N);
    let mut f: Vec<Triangle> = Vec::new();
    walls(&ear, EAR_LO, ENTRY_Z, true, &mut f);
    cap(&ear, Some(&ear_hole[..]), ENTRY_Z, true, &mut f);
    walls(&ear_hole, EAR_LO, ENTRY_Z, false, &mut f);
    cap(&ear, Some(&ear_hole[..]), EAR_LO, false, &mut f);
    if let Some((ur, z0, z1)) = upper {
        let plate = rect(0.0, 0.0, 40.0, 40.0);
        let plate_hole = circle(C, ur, N);
        walls(&plate, z0, z1, true, &mut f);
        cap(&plate, Some(&plate_hole[..]), z1, true, &mut f);
        walls(&plate_hole, z0, z1, false, &mut f);
        cap(&plate, Some(&plate_hole[..]), z0, false, &mut f);
    }
    Mesh::from_facets(f)
}

/// Single body: ear wall `1.5` (or `ear_r`) from Z20 down to Z12, then a slow
/// cone (`Z12..11.24`, `ear_r -> lower_r`), then `lower_r` down to Z0.
fn slow_cone_body_mesh(ear_r: f64, lower_r: f64) -> Mesh {
    let plate = rect(0.0, 0.0, 40.0, 40.0);
    let top_hole = circle(C, ear_r, N);
    let bot_hole = circle(C, lower_r, N);
    let mut f: Vec<Triangle> = Vec::new();
    walls(&plate, 0.0, ENTRY_Z, true, &mut f);
    cap(&plate, Some(&top_hole[..]), ENTRY_Z, true, &mut f);
    walls(&top_hole, EAR_LO, ENTRY_Z, false, &mut f);
    ring_band(ear_r, EAR_LO, lower_r, 11.24, false, &mut f);
    walls(&bot_hole, 0.0, 11.24, false, &mut f);
    cap(&plate, Some(&bot_hole[..]), 0.0, false, &mut f);
    Mesh::from_facets(f)
}

/// Straight hole Z0..20 (`radius`) with an optional horizontal seam at `seam_z`.
fn straight_split_mesh(radius: f64, seam_z: Option<f64>) -> Mesh {
    let block = rect(0.0, 0.0, 40.0, 40.0);
    let hole = circle(C, radius, N);
    let mut f: Vec<Triangle> = Vec::new();
    walls(&block, 0.0, ENTRY_Z, true, &mut f);
    cap(&block, Some(&hole[..]), ENTRY_Z, true, &mut f);
    if let Some(sz) = seam_z {
        walls(&hole, sz, ENTRY_Z, false, &mut f);
        walls(&hole, 0.0, sz, false, &mut f);
    } else {
        walls(&hole, 0.0, ENTRY_Z, false, &mut f);
    }
    cap(&block, Some(&hole[..]), 0.0, false, &mut f);
    Mesh::from_facets(f)
}

fn tap_drill(diameter: f64) -> Tool {
    let mut d = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog drill");
    d.diameter = diameter;
    d.shank_d = diameter;
    d.flute_len = 35.0;
    d.shank_len = 35.0;
    d
}

#[allow(clippy::too_many_arguments)]
fn run_upper_job(
    part: Mesh,
    stock_hi: f64,
    drill_r: f64,
    drill_entry: f64,
    drill_floor: f64,
    thread_entry: f64,
    thread_floor: f64,
    thread_through: bool,
    flute_len: f64,
    break_through: Option<f64>,
    insert: Option<ThreadInsert>,
) -> Vec<String> {
    let mut tm = thread_mill(1.8, 0.75, 0.4, 0.5);
    tm.flute_len = flute_len;
    tm.shank_d = 1.0;
    tm.shank_len = 35.0;
    let hole = Hole { xy: Point2::new(C.0, C.1), radius: drill_r, entry_z: thread_entry, floor_z: thread_floor, through: thread_through, stepped: false };
    run_holes(part, stock_hi, (drill_entry, drill_floor), vec![hole], (tm, 0.5), break_through, insert)
}

/// Drills at the radius of the first record, from `drill.0` to `drill.1`, and
/// threads each record with the mill `tm` at `pitch`. What blocks the post comes back.
pub(super) fn run_holes(
    part: Mesh,
    stock_hi: f64,
    drill: (f64, f64),
    holes: Vec<Hole>,
    tool: (Tool, f64),
    break_through: Option<f64>,
    insert: Option<ThreadInsert>,
) -> Vec<String> {
    run_drilled(part, stock_hi, (holes[0].radius, drill.0, drill.1), holes, tool, break_through, insert)
}

/// [`run_holes`] with a drill of its own radius: `drill.0`.
pub(super) fn run_drilled(
    part: Mesh,
    stock_hi: f64,
    (drill_r, drill_entry, drill_floor): (f64, f64, f64),
    holes: Vec<Hole>,
    (tm, pitch): (Tool, f64),
    break_through: Option<f64>,
    insert: Option<ThreadInsert>,
) -> Vec<String> {
    let thread_entry = holes[0].entry_z;
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", part));
    let loc = Location { pos: Point3::new(C.0, C.1, -4.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 44.0, dy: 44.0, dz: stock_hi + 4.0 }, loc).expect("stock"));
    h.execute(&world, AddTool::new(&world, "DRILL", tap_drill(drill_r * 2.0)).expect("drill"));
    h.execute(&world, AddTool::new(&world, "TM", tm).expect("thread mill"));

    let drill_params = OpParams::Drill {
        break_through: Some(1.5),
        break_through_from: Default::default(),
        clearance_z: Height::fixed(stock_hi + 10.0),
        retract_z: None,
        top_z: Height::fixed(drill_entry + 2.0),
        bottom_z: None,
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell: 0.0,
        feed: 130.0,
        plunge_feed: 100.0,
        holes: vec![Hole { xy: Point2::new(C.0, C.1), radius: drill_r, entry_z: drill_entry, floor_z: drill_floor, through: true, stepped: false }],
        cross: Vec::new(),
        picks: Default::default(),
        deep_peck: None,
    };
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DRILL", SrcRef::Entity("part".into()), drill_params).expect("drill op"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("gen drill"));

    let thread_params = OpParams::Thread {
        clearance_z: Height::fixed(stock_hi + 10.0),
        retract_z: None,
        top_z: Height::fixed(thread_entry),
        bottom_z: None,
        infeed: 0.1,
        feed: 300.0,
        plunge_feed: 120.0,
        climb: true,
        holes,
        pitch: Some(pitch),
        hand: ThreadHand::Right,
        external: false,
        passes: Default::default(),
        break_through,
        insert,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Thread1", "TM", SrcRef::Entity("part".into()), thread_params).expect("thread op"));
    if let Some(d) = model::find_by_name(&world, "Drill1")
        && status_of(&world, &d) == operation::OpStatus::Stale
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

#[test]
fn cut_into_upper_plate_above_entry_is_refused_without_break_through_wording() {
    let cases = [
        ("M3 STI r1.5648 + upper D3.2 long flute", ear_with_upper_mesh(1.5, Some((1.6, 20.0, 32.0))), 32.0, 1.5648, true, 15.0, Some(M3_STI)),
        ("M3 STI r1.5648 + upper D3.2 short flute", ear_with_upper_mesh(1.5, Some((1.6, 20.0, 24.0))), 24.0, 1.5648, true, 0.5, Some(M3_STI)),
        ("M3 STI r1.5 + upper D3.07 short flute", ear_with_upper_mesh(1.5, Some((1.535, 20.0, 24.0))), 24.0, 1.5, true, 0.5, Some(M3_STI)),
        ("ordinary M3 + upper D2.6 long flute", ear_with_upper_mesh(1.25, Some((1.3, 20.0, 32.0))), 32.0, 1.25, true, 15.0, None),
        ("blind M3 STI r1.5648 + upper D3.2", ear_with_upper_mesh(1.5, Some((1.6, 20.0, 32.0))), 32.0, 1.5648, false, 15.0, Some(M3_STI)),
        ("gap upper plate Z24..32 long flute", ear_with_upper_mesh(1.5, Some((1.6, 24.0, 32.0))), 32.0, 1.5648, true, 15.0, Some(M3_STI)),
    ];
    for (label, mesh, stock_hi, drill_r, through, flute, insert) in cases {
        let gate = run_upper_job(mesh, stock_hi, drill_r, stock_hi, EAR_LO, ENTRY_Z, EAR_LO, through, flute, None, insert);
        assert!(!gate.is_empty(), "{label}: cut into upper plate must refuse to post");
        let joined = gate.join("\n");
        assert!(!joined.contains("through-hole break-through"), "{label}: upper-plate hit must not blame break-through: {gate:?}");
    }
}

/// Single body with an upper slow cone above `Z20`: ear wall `1.5` (`Z12..20`),
/// cone `Z20..20.76` (`1.5 -> upper_r`), then `upper_r` up to `Z32`.
fn upper_slow_cone_body_mesh(ear_r: f64, upper_r: f64) -> Mesh {
    let plate = rect(0.0, 0.0, 40.0, 40.0);
    let bot_hole = circle(C, ear_r, N);
    let top_hole = circle(C, upper_r, N);
    let mut f: Vec<Triangle> = Vec::new();
    walls(&plate, EAR_LO, 32.0, true, &mut f);
    cap(&plate, Some(&top_hole[..]), 32.0, true, &mut f);
    walls(&top_hole, 20.76, 32.0, false, &mut f);
    ring_band(upper_r, 20.76, ear_r, ENTRY_Z, false, &mut f);
    walls(&bot_hole, EAR_LO, ENTRY_Z, false, &mut f);
    cap(&plate, Some(&bot_hole[..]), EAR_LO, false, &mut f);
    Mesh::from_facets(f)
}

#[test]
fn slow_cone_below_exit_and_above_entry_is_refused_in_single_body_job() {
    let lower_cases = [
        ("lower M3 STI r1.5 cone to 1.575 bt=3", slow_cone_body_mesh(1.5, 1.575), 1.5, Some(3.0), Some(M3_STI)),
        ("lower ordinary M3 r1.25 cone to 1.325 bt=3", slow_cone_body_mesh(1.25, 1.325), 1.25, Some(3.0), None),
        ("lower ordinary M3 r1.25 cone to 1.325 default bt", slow_cone_body_mesh(1.25, 1.325), 1.25, None, None),
    ];
    for (label, mesh, drill_r, bt, insert) in lower_cases {
        let gate = run_upper_job(mesh, ENTRY_Z, drill_r, ENTRY_Z, 0.0, ENTRY_Z, EAR_LO, true, 15.0, bt, insert);
        assert!(!gate.is_empty(), "{label}: slow cone into wider lower wall must refuse to post");
    }

    for (label, through, insert, drill_r, upper_r) in [
        ("upper through M3 STI cone", true, Some(M3_STI), 1.5, 1.575),
        ("upper blind M3 STI cone", false, Some(M3_STI), 1.5, 1.575),
        ("upper blind ordinary M3 cone", false, None, 1.25, 1.325),
    ] {
        let gate = run_upper_job(
            upper_slow_cone_body_mesh(drill_r, upper_r),
            32.0,
            drill_r,
            32.0,
            EAR_LO,
            ENTRY_Z,
            EAR_LO,
            through,
            15.0,
            None,
            insert,
        );
        assert!(!gate.is_empty(), "{label}: slow cone into wider upper wall must refuse to post");
    }
}

/// Ear `Z0..20` with an entry edge chamfer `1.55@20.0 -> 1.5@19.95`, or
/// single-body wide counterbore `r=2.0` (`Z20..24`) over `r=1.5` (`Z0..20`).
fn chamfered_or_counterbored_mesh(counterbore_r: Option<f64>) -> Mesh {
    let block = rect(0.0, 0.0, 40.0, 40.0);
    let inner = circle(C, 1.5, N);
    let mut f: Vec<Triangle> = Vec::new();
    match counterbore_r {
        None => {
            let outer = circle(C, 1.55, N);
            walls(&block, 0.0, ENTRY_Z, true, &mut f);
            cap(&block, Some(&outer[..]), ENTRY_Z, true, &mut f);
            ring_band(1.55, ENTRY_Z, 1.5, ENTRY_Z - 0.05, false, &mut f);
            walls(&inner, 0.0, ENTRY_Z - 0.05, false, &mut f);
            cap(&block, Some(&inner[..]), 0.0, false, &mut f);
        }
        Some(cr) => {
            let outer = circle(C, cr, N);
            let z_top = 24.0;
            walls(&block, 0.0, z_top, true, &mut f);
            cap(&block, Some(&outer[..]), z_top, true, &mut f);
            walls(&outer, ENTRY_Z, z_top, false, &mut f);
            cap(&outer, Some(&inner[..]), ENTRY_Z, true, &mut f);
            walls(&inner, 0.0, ENTRY_Z, false, &mut f);
            cap(&block, Some(&inner[..]), 0.0, false, &mut f);
        }
    }
    Mesh::from_facets(f)
}

#[test]
fn upper_controls_and_split_straight_holes_under_declared_entry_stay_clean() {
    let controls = [
        ("ear alone", ear_with_upper_mesh(1.5, None), ENTRY_Z, 1.5648, ENTRY_Z, ENTRY_Z, EAR_LO, true, 15.0, Some(M3_STI)),
        ("upper D3.8 wider than STI major", ear_with_upper_mesh(1.5, Some((1.9, 20.0, 32.0))), 32.0, 1.5648, 32.0, ENTRY_Z, EAR_LO, true, 15.0, Some(M3_STI)),
        ("upper D3.2 wider than ordinary M3 major", ear_with_upper_mesh(1.25, Some((1.6, 20.0, 32.0))), 32.0, 1.25, 32.0, ENTRY_Z, EAR_LO, true, 15.0, None),
        ("entry chamfer below Z20", chamfered_or_counterbored_mesh(None), ENTRY_Z, 1.5648, ENTRY_Z, ENTRY_Z, EAR_LO, true, 15.0, Some(M3_STI)),
        ("wide counterbore r2.0 above Z20", chamfered_or_counterbored_mesh(Some(2.0)), 24.0, 1.5648, 24.0, ENTRY_Z, EAR_LO, true, 15.0, Some(M3_STI)),
    ];
    for (label, mesh, stock_hi, drill_r, drill_entry, thread_entry, thread_floor, through, flute, insert) in controls {
        let gate = run_upper_job(mesh, stock_hi, drill_r, drill_entry, EAR_LO, thread_entry, thread_floor, through, flute, None, insert);
        assert_eq!(gate, Vec::<String>::new(), "{label}: control must stay clean");
    }

    for seam in [None, Some(19.95), Some(18.0)] {
        for through in [true, false] {
            let gate = run_upper_job(
                straight_split_mesh(1.5, seam), ENTRY_Z, 1.5648, ENTRY_Z, 0.0, ENTRY_Z, 8.0, through, 15.0, None, Some(M3_STI),
            );
            assert_eq!(gate, Vec::<String>::new(), "entry=20 straight hole seam {seam:?} through={through} must stay clean");
        }
    }
    for seam in [None, Some(18.0), Some(18.05), Some(17.9)] {
        for through in [true, false] {
            let gate = run_upper_job(
                straight_split_mesh(1.5, seam), ENTRY_Z, 1.5648, ENTRY_Z, 0.0, 18.0, 8.0, through, 0.5, None, Some(M3_STI),
            );
            assert_eq!(gate, Vec::<String>::new(), "short-flute entry=18 seam {seam:?} through={through} must stay clean");
        }
    }
}
