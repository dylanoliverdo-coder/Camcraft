//! #9539: a drill in a pattern folder hops laterally at a low Retract, with the first place
//! off the block. At copy 3 the cutter goes through a wall that Setup1 left standing on a
//! carried model stock, and the program posts with no finding.
//!
//! Provenance: the job of issue #9539, our own synthetic fixtures; no vendor material.
//!
//! Gate map (#9539): covers app::operation (rapid_copies), sim::stock_sim (thin_gaps),
//! app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{
    ActivateSetup, AddTool, CreateOperation, CreatePatternFolder, CreateSetup, GenerateOperation, History, ImportModel, SetSetupStockSource, SetStock, SetStockSourceOnly,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::{Location, PatternKind};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};

use super::low_hop_beside_9001::{catalog_tool, long_mill, slot};

const LAND: f64 = 28.0;
type On = [f64; 5];

fn blank(on: &[On]) -> Mesh {
    let lines = |i: usize| {
        let mut v: Vec<f64> = on.iter().flat_map(|b| [b[i], b[i + 1]]).chain([-40.0, 40.0]).collect();
        v.sort_by(f64::total_cmp);
        v.dedup();
        v
    };
    let (xs, ys) = (lines(0), lines(2));
    let (nx, ny) = (xs.len() as i32 - 1, ys.len() as i32 - 1);
    let top = |i: i32, j: i32| {
        if i < 0 || j < 0 || i >= nx || j >= ny {
            return 0.0;
        }
        let (x, y) = ((xs[i as usize] + xs[i as usize + 1]) / 2.0, (ys[j as usize] + ys[j as usize + 1]) / 2.0);
        on.iter().filter(|b| x > b[0] && x < b[1] && y > b[2] && y < b[3]).map(|b| b[4]).fold(LAND, f64::max)
    };
    let mut heights: Vec<f64> = on.iter().map(|b| b[4]).chain([0.0, LAND]).collect();
    heights.sort_by(f64::total_cmp);
    heights.dedup();
    let mut t = Vec::new();
    let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| t.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
    for i in 0..nx {
        for j in 0..ny {
            let (x0, x1, y0, y1) = (xs[i as usize], xs[i as usize + 1], ys[j as usize], ys[j as usize + 1]);
            let z = top(i, j);
            let p = Point3::new;
            quad(p(x0, y0, z), p(x1, y0, z), p(x1, y1, z), p(x0, y1, z));
            quad(p(x0, y0, 0.0), p(x0, y1, 0.0), p(x1, y1, 0.0), p(x1, y0, 0.0));
            for (di, dj, a, b) in [(1, 0, (x1, y0), (x1, y1)), (-1, 0, (x0, y1), (x0, y0)), (0, 1, (x1, y1), (x0, y1)), (0, -1, (x0, y0), (x1, y0))] {
                for w in heights.windows(2).filter(|w| w[0] >= top(i + di, j + dj) && w[1] <= z) {
                    quad(p(a.0, a.1, w[0]), p(b.0, b.1, w[0]), p(b.0, b.1, w[1]), p(a.0, a.1, w[1]));
                }
            }
        }
    }
    Mesh::from_facets(t)
}

struct WallCase {
    retract_z: f64,
    wall_width: f64,
    hole_y: f64,
    wall_y: (f64, f64),
    wall_z: f64,
    tip_angle: Option<f64>,
    copies: u32,
    want: bool,
    note_copy: Option<&'static str>,
    what: &'static str,
}

fn carried_wall_case(c: &WallCase, with_slots: bool) -> (bool, Option<String>, Vec<Warning>, Vec<String>) {
    let w = camcraft_app::world::new_world();
    let mut h = History::default();
    let boss = if with_slots {
        [-4.0484, 7.2516, c.wall_y.0, c.wall_y.1, c.wall_z]
    } else {
        [0.2516, 0.2516 + c.wall_width.max(0.0), c.wall_y.0, c.wall_y.1, c.wall_z]
    };
    let on: &[On] = if !with_slots && c.wall_width <= 0.0 { &[] } else { &[boss] };
    h.execute(&w, ImportModel::from_mesh("blank", blank(on)));
    h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("Setup1"));
    h.execute(&w, SetStock::new(&w, StockShape::FromModel { source: "blank".into() }, Location::default()).expect("stock"));
    h.execute(&w, SetStockSourceOnly::new(&w, true).expect("raw stock only"));

    let mut drill_tool = Tool { diameter: 12.0, flute_len: 30.0, shank_d: 12.0, shank_len: 30.0, holder_d: 12.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    if let Some(a) = c.tip_angle {
        drill_tool.tip_angle = a;
    }
    let mill_tool = Tool { diameter: 12.0, shank_d: 12.0, ..long_mill() };
    h.execute(&w, AddTool::new(&w, "Drill", drill_tool).expect("drill tool"));
    h.execute(&w, AddTool::new(&w, "Mill", mill_tool).expect("mill tool"));
    h.execute(&w, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 6.0))));

    // Setup1: two slots leaving a wall of `wall_width` mm starting at X = 0.2516,
    // or a non-crediting probe on `part` so `Setup1` is active while `PriorPlan` has no copy grid.
    if with_slots {
        let slot2_x = 0.2516 + c.wall_width + 6.0;
        for (name, x) in [("Slot1", -5.7484), ("Slot2", slot2_x)] {
            let mut p = slot(x, 12.0);
            let OpParams::Slot { a, b, bottom_z, top_z, .. } = &mut p else { panic!("a slot") };
            *a = Point2::new(x, -60.0);
            *b = Point2::new(x, 60.0);
            *bottom_z = Height::fixed(28.0);
            *top_z = Height::fixed(c.wall_z);
            h.execute(&w, CreateOperation::new(&w, name, "Mill", SrcRef::Stock, p).expect("slot"));
            h.execute(&w, GenerateOperation::new(&w, name).expect("slot path"));
        }
    } else {
        h.execute(&w, AddTool::new(&w, "PRB-0400", catalog_tool("PRB-0400")).expect("probe tool"));
        let mut p = super::declared_over_9073::probe();
        if let OpParams::Probe { target, .. } = &mut p {
            *target = [0.0, 0.0, 6.0];
        }
        h.execute(&w, CreateOperation::new(&w, "AirSlot", "PRB-0400", SrcRef::Entity("part".into()), p).expect("probe"));
        h.execute(&w, GenerateOperation::new(&w, "AirSlot").expect("probe path"));
    }

    h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
    h.execute(&w, ActivateSetup::new(&w, Some("Setup2")).expect("activate"));

    let hole = |x: f64| Hole { xy: Point2::new(x, c.hole_y), radius: 6.0, entry_z: 28.5, floor_z: 27.5, through: false, stepped: false };
    let params = OpParams::Drill {
        clearance_z: Height::fixed(55.0),
        retract_z: Some(Height::fixed(c.retract_z)),
        top_z: Height::fixed(c.retract_z),
        bottom_z: None,
        cycle: CycleChoice::Spot,
        peck: 0.0,
        dwell: 0.0,
        feed: 300.0,
        plunge_feed: 90.0,
        holes: vec![hole(-23.748), hole(26.252)],
        cross: vec![],
        break_through: None,
        break_through_from: Default::default(),
        picks: Default::default(),
        deep_peck: None,
    };
    h.execute(&w, CreateOperation::new(&w, "Drill1", "Drill", SrcRef::Entity("part".into()), params).expect("drill"));
    if c.copies > 1 {
        let row = PatternKind::Linear { dir: [0.0, 1.0, 0.0], count: c.copies, spacing: 4.0 };
        h.execute(&w, CreatePatternFolder::new(&w, &row, Default::default(), &["Drill1".to_owned()]).expect("folder"));
        if with_slots {
            for name in ["Slot1", "Slot2"] {
                h.execute(&w, GenerateOperation::new(&w, name).expect("slot path again"));
            }
        } else {
            h.execute(&w, GenerateOperation::new(&w, "AirSlot").expect("air slot again"));
        }
    }
    h.execute(&w, GenerateOperation::new(&w, "Drill1").expect("drill path"));
    let tp = model::toolpath_of(&w, &model::find_by_name(&w, "Drill1").expect("op")).expect("path");
    let far = |m: &camcraft_app::cl::Move| (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 20.0 && (m.from.z - c.retract_z).abs() < 1e-9 && (m.to.z - c.retract_z).abs() < 1e-9;
    let at = tp.path.moves.iter().position(|m| m.kind == MoveKind::Rapid && far(m)).expect("the lateral hop");
    (tp.warnings.contains(&Warning::RapidInStock { at }), posting::post_setup_unwritten(&w).err(), tp.warnings.clone(), tp.path.notes.clone())
}

const CARRIED_WALL_ROWS: &[WallCase] = &[
    WallCase { retract_z: 29.5, wall_width: 2.0, hole_y: -44.3066, wall_y: (-31.0571, -30.5571), wall_z: 30.0, tip_angle: None, copies: 3, want: false, note_copy: None, what: "#9539 exact (0.5 Y x 2 X, Z30, 118 deg cone clears)" },
    WallCase { retract_z: 29.5, wall_width: 2.0, hole_y: -44.3066, wall_y: (-31.30, -30.80), wall_z: 30.0, tip_angle: None, copies: 3, want: false, note_copy: None, what: "mid-grid-phase 0.5 Y wall Z30 (118 deg cone clears)" },
    WallCase { retract_z: 29.5, wall_width: 2.0, hole_y: -44.3066, wall_y: (-31.0571, -30.5571), wall_z: 33.5, tip_angle: None, copies: 3, want: true, note_copy: Some("copy 3 "), what: "#9539 exact with Z33.5 wall hits 118 deg cone" },
    WallCase { retract_z: 29.5, wall_width: 2.0, hole_y: -44.3066, wall_y: (-31.0571, -30.5571), wall_z: 30.0, tip_angle: Some(180.0), copies: 3, want: true, note_copy: Some("copy 3 "), what: "#9539 exact with 180 deg flat end hits Z30 wall" },
    WallCase { retract_z: 29.5, wall_width: 2.0, hole_y: -44.3066, wall_y: (-31.30, -30.80), wall_z: 33.5, tip_angle: None, copies: 3, want: true, note_copy: Some("copy 3 "), what: "mid-grid-phase 0.5 Y wall Z33.5 hits 118 deg cone" },
    WallCase { retract_z: 29.5, wall_width: 2.0, hole_y: -44.3066, wall_y: (-31.30, -30.80), wall_z: 30.0, tip_angle: Some(180.0), copies: 3, want: true, note_copy: Some("copy 3 "), what: "mid-grid-phase 0.5 Y wall Z30 hits 180 deg flat end" },
    WallCase { retract_z: 29.5, wall_width: 2.0, hole_y: -48.3066, wall_y: (-31.0571, -30.5571), wall_z: 33.5, tip_angle: None, copies: 4, want: true, note_copy: Some("copy 4 "), what: "4-copy Z33.5 0.5 Y wall hits 118 deg cone" },
    WallCase { retract_z: 29.5, wall_width: 0.5, hole_y: -48.3066, wall_y: (-31.0571, -30.5571), wall_z: 33.5, tip_angle: None, copies: 4, want: true, note_copy: Some("copy 4 "), what: "4-copy Z33.5 0.5 X x 0.5 Y wall hits 118 deg cone" },
    WallCase { retract_z: 29.5, wall_width: 2.0, hole_y: -46.5, wall_y: (-31.0571, -30.5571), wall_z: 34.0, tip_angle: None, copies: 4, want: true, note_copy: Some("copy 4 "), what: "outside-first Z34 0.5 Y 118 deg" },
    WallCase { retract_z: 29.5, wall_width: 2.0, hole_y: -46.5, wall_y: (-31.0571, -30.5571), wall_z: 30.0, tip_angle: Some(180.0), copies: 4, want: true, note_copy: Some("copy 4 "), what: "outside-first Z30 0.5 Y 180 deg" },
    WallCase { retract_z: 30.5, wall_width: 2.0, hole_y: -44.3066, wall_y: (-31.0571, -30.5571), wall_z: 30.0, tip_angle: None, copies: 3, want: false, note_copy: None, what: "control: Retract Z30.5 clears Z30 wall" },
    WallCase { retract_z: 29.5, wall_width: -2.0, hole_y: -44.3066, wall_y: (-31.0571, -30.5571), wall_z: 30.0, tip_angle: None, copies: 3, want: false, note_copy: None, what: "control: Setup1 cuts wall away" },
    WallCase { retract_z: 29.5, wall_width: 2.0, hole_y: -44.3066, wall_y: (-31.0571, -30.5571), wall_z: 30.0, tip_angle: None, copies: 1, want: false, note_copy: None, what: "control: 1 copy only off stock" },
    WallCase { retract_z: 29.5, wall_width: 2.0, hole_y: -44.3066, wall_y: (-31.0571, -30.5571), wall_z: 30.0, tip_angle: None, copies: 2, want: false, note_copy: None, what: "control: 2 copies clear of wall" },
];

#[test]
fn copy_3_lateral_rapid_through_carried_wall_is_held() {
    for c in CARRIED_WALL_ROWS {
        let (warned, post_err, warns, notes) = carried_wall_case(c, true);
        assert_eq!(warned, c.want, "{} (slots): warns={warns:?} notes={notes:?}", c.what);
        assert_eq!(post_err.is_some(), c.want, "{} (slots): post_err={post_err:?} warns={warns:?}", c.what);
    }
}

#[test]
fn uncut_carried_wall_without_prior_cuts_uses_carried_solids_and_cone() {
    for c in CARRIED_WALL_ROWS {
        let (warned, post_err, warns, notes) = carried_wall_case(c, false);
        assert_eq!(warned, c.want, "{} (uncut carried): warns={warns:?} notes={notes:?}", c.what);
        assert_eq!(post_err.is_some(), c.want, "{} (uncut carried): post_err={post_err:?} warns={warns:?}", c.what);
        if let Some(prefix) = c.note_copy {
            assert!(notes.iter().any(|n| n.starts_with(prefix)), "{} (uncut carried): expected note starting with {prefix:?}, got {notes:?}", c.what);
        }
    }
}

#[test]
fn single_setup_cut_clearing_copy_1_only_holds_later_copy() {
    let w = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("Setup1"));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 80.0, dy: 80.0, dz: 30.0 }, Location::default()).expect("stock"));
    let drill_tool = Tool { diameter: 12.0, tip_angle: 180.0, flute_len: 30.0, shank_d: 12.0, shank_len: 30.0, holder_d: 12.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    let mill_tool = Tool { diameter: 14.0, shank_d: 14.0, ..long_mill() };
    h.execute(&w, AddTool::new(&w, "Drill", drill_tool).expect("drill"));
    h.execute(&w, AddTool::new(&w, "Mill", mill_tool).expect("mill"));
    h.execute(&w, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 6.0))));

    // Keep all copies strictly inside the 80x80 stock; clear both holes along Y and only Copy 1's bridge at Y-10.
    for (name, a_pt, b_pt, w_slot) in [
        ("HoleCut1", Point2::new(-24.0, -50.0), Point2::new(-24.0, 50.0), 20.0),
        ("HoleCut2", Point2::new(26.0, -50.0), Point2::new(26.0, 50.0), 20.0),
        ("BridgeCut", Point2::new(-30.0, -10.0), Point2::new(30.0, -10.0), 14.0),
    ] {
        let mut p = slot(0.0, w_slot);
        if let OpParams::Slot { a, b, bottom_z, top_z, .. } = &mut p {
            *a = a_pt;
            *b = b_pt;
            *bottom_z = Height::fixed(20.0);
            *top_z = Height::fixed(30.0);
        }
        h.execute(&w, CreateOperation::new(&w, name, "Mill", SrcRef::Stock, p).expect("cut"));
        h.execute(&w, GenerateOperation::new(&w, name).expect("cut path"));
    }

    let hole = |x: f64| Hole { xy: Point2::new(x, -10.0), radius: 6.0, entry_z: 28.5, floor_z: 25.0, through: false, stepped: false };
    let params = OpParams::Drill {
        clearance_z: Height::fixed(55.0),
        retract_z: Some(Height::fixed(29.5)),
        top_z: Height::fixed(29.5),
        bottom_z: None,
        cycle: CycleChoice::Spot,
        peck: 0.0,
        dwell: 0.0,
        feed: 300.0,
        plunge_feed: 90.0,
        holes: vec![hole(-23.748), hole(26.252)],
        cross: vec![],
        break_through: None,
        break_through_from: Default::default(),
        picks: Default::default(),
        deep_peck: None,
    };
    h.execute(&w, CreateOperation::new(&w, "Drill1", "Drill", SrcRef::Entity("part".into()), params).expect("drill"));
    let row = PatternKind::Linear { dir: [0.0, 1.0, 0.0], count: 3, spacing: 8.0 };
    h.execute(&w, CreatePatternFolder::new(&w, &row, Default::default(), &["Drill1".to_owned()]).expect("folder"));
    for name in ["HoleCut1", "HoleCut2", "BridgeCut"] {
        h.execute(&w, GenerateOperation::new(&w, name).expect("cut again"));
    }
    h.execute(&w, GenerateOperation::new(&w, "Drill1").expect("drill path"));
    let tp = model::toolpath_of(&w, &model::find_by_name(&w, "Drill1").expect("op")).expect("path");
    let far = |m: &camcraft_app::cl::Move| (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 20.0 && (m.from.z - 29.5).abs() < 1e-9 && (m.to.z - 29.5).abs() < 1e-9;
    let at = tp.path.moves.iter().position(|m| m.kind == MoveKind::Rapid && far(m)).expect("the lateral hop");
    assert!(tp.warnings.contains(&Warning::RapidInStock { at }), "expected lateral hit at copy 2+: {:?}", tp.warnings);
    assert!(posting::post_setup_unwritten(&w).is_err(), "copy 2+ must be refused");
}
