//! #9670: steep flanks, crossing thin teeth, fine cusps, non-quarter thin
//! features, and `Body::holding_bounds` across grid-cell gaps.
//!
//! Provenance: synthetic fixtures and MCP scenarios from #9670; no vendor
//! material.
//!
//! Gate map (#9670): covers `stock_sim::side_reach`, `stock_sim::carry_cover`,
//! `stock_sim::carry_bounds`, and `operation::rapid_stack` / `floor_refusal`.

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, DeleteOperation, DxfOptions,
    GenerateOperation, History, ImportDxf, ImportModel, SetStock,
};
use camcraft_app::drilling::Hole;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, OpType, SrcRef};
use camcraft_app::posting;
use camcraft_app::setup_stock;
use camcraft_app::setup_turn::TurnPivot;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{TaperTip, Tool, ToolKind, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

fn cat_tool(name: &str) -> Tool {
    let base = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
    Tool { flute_len: 50.0, shank_len: 30.0, holder_d: base.diameter, holder_len: 25.0, ..base }
}

fn taper_tool(tip_angle: f64) -> Tool {
    let base = cat_tool("EM-0600-4FL");
    Tool { kind: ToolKind::Taper, tip_angle, tip_form: TaperTip::Sharp, tip_diameter: 0.0, ..base }
}

fn face_params(top: f64, cut: f64, stepdown: f64, stepover: f64, clearance: f64) -> OpParams {
    let mut p = operation::seed_params(OpType::Face.ordinal());
    let OpParams::Face { clearance_z, cut_z, top_z, stepdown: sd, stepover: so, .. } = &mut p else {
        panic!("face seed");
    };
    *clearance_z = Height::fixed(clearance);
    *cut_z = Height::fixed(cut);
    *top_z = Some(Height::fixed(top));
    *sd = Some(stepdown);
    *so = stepover;
    p
}

fn slot_params(a: [f64; 2], b: [f64; 2], width: f64, top_z: f64, bottom_z: f64, floor_r: f64) -> OpParams {
    let mut p = operation::seed_params(OpType::Slot.ordinal());
    let OpParams::Slot {
        a: pa,
        b: pb,
        width: w,
        clearance_z,
        retract_z,
        top_z: tz,
        bottom_z: bz,
        floor_radius,
        stepdown,
        stepover,
        feed,
        plunge_feed,
        ..
    } = &mut p
    else {
        panic!("slot seed");
    };
    *pa = Point2::new(a[0], a[1]);
    *pb = Point2::new(b[0], b[1]);
    *w = width;
    *clearance_z = Height::fixed(40.0);
    *retract_z = Some(Height::fixed(30.0));
    *tz = Height::fixed(top_z);
    *bz = Height::fixed(bottom_z);
    *floor_radius = floor_r;
    *stepdown = 20.0;
    *stepover = 3.0;
    *feed = 1200.0;
    *plunge_feed = 600.0;
    p
}

fn trace_params(top_z: f64, bottom_z: f64, stepdown: f64) -> OpParams {
    let mut p = operation::seed_params(OpType::Trace.ordinal());
    let OpParams::Trace {
        clearance_z, retract_z, top_z: tz, bottom_z: bz, stepdown: sd, feed, plunge_feed, ..
    } = &mut p
    else {
        panic!("trace seed");
    };
    *clearance_z = Height::fixed(40.0);
    *retract_z = Some(Height::fixed(30.0));
    *tz = Height::fixed(top_z);
    *bz = Height::fixed(bottom_z);
    *sd = stepdown;
    *feed = 1200.0;
    *plunge_feed = 600.0;
    p
}

fn drill_hop(h1: [f64; 2], h2: [f64; 2], hop_z: f64, entry_z: f64, floor_z: f64) -> OpParams {
    let hole = |xy: [f64; 2]| Hole {
        xy: Point2::new(xy[0], xy[1]),
        radius: 3.0,
        entry_z,
        floor_z,
        through: false,
        stepped: false,
    };
    let mut p = operation::seed_params(OpType::Drill.ordinal());
    let OpParams::Drill { clearance_z, retract_z, top_z, holes, .. } = &mut p else {
        panic!("drill seed");
    };
    *clearance_z = Height::fixed(50.0);
    *retract_z = Some(Height::fixed(hop_z));
    *top_z = Height::fixed(hop_z);
    *holes = vec![hole(h1), hole(h2)];
    p
}

fn lines_dxf(xs: &[f64]) -> String {
    let mut out = vec!["0", "SECTION", "2", "HEADER", "9", "$INSUNITS", "70", "4", "0", "ENDSEC", "0", "SECTION", "2", "ENTITIES"]
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>();
    for &x in xs {
        out.extend(["0".into(), "LINE".into(), "8".into(), "0".into(), "10".into(), format!("{x}"), "20".into(), "-12.0".into(), "30".into(), "0.0".into(), "11".into(), format!("{x}"), "21".into(), "12.0".into(), "31".into(), "0.0".into()]);
    }
    out.extend(["0".into(), "ENDSEC".into(), "0".into(), "EOF".into()]);
    out.join("\n")
}

fn add_and_gen(w: &World, h: &mut History, name: &str, tool: &str, src: SrcRef, params: OpParams) {
    h.execute(w, CreateOperation::new(w, name, tool, src, params).expect("create"));
    h.execute(w, GenerateOperation::new(w, name).expect("gen"));
}

fn setup_base(dx: f64, dy: f64, dz: f64) -> (World, History) {
    let w = new_world();
    let mut h = History::default();
    h.execute(&w, ImportModel::from_mesh("part", cube(Point3::new(-4.0, -4.0, 0.0), Point3::new(4.0, 4.0, 4.0))));
    h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("s1"));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx, dy, dz }, Default::default()).expect("stock"));
    h.execute(&w, AddTool::new(&w, "Mill6", cat_tool("EM-0600-4FL")).expect("mill"));
    h.execute(&w, AddTool::new(&w, "ThinDrill", cat_tool("DR-0600")).expect("drill"));
    (w, h)
}

fn check_rapid(w: &World, h: &mut History, y: f64, z: [f64; 3], expect_hold: bool, label: &str) {
    add_and_gen(w, h, "D2", "ThinDrill", SrcRef::Entity("part".into()), drill_hop([-30.0, y], [30.0, y], z[0], z[1], z[2]));
    let e = model::find_by_name(w, "D2").expect("d2");
    let warns = model::toolpath_of(w, &e).expect("path").warnings;
    let has_rapid = warns.iter().any(|w| matches!(w, Warning::RapidInStock { .. }));
    let post = posting::post_setup_unwritten(w);
    if expect_hold {
        assert!(has_rapid && post.is_err(), "{label}: expected hold, warns={warns:?}");
    } else {
        assert!(!has_rapid && warns.is_empty() && post.is_ok(), "{label}: expected clean post, warns={warns:?} post={post:?}");
    }
    h.execute(w, DeleteOperation::new(w, "D2").expect("del"));
}

#[test]
fn case1_steep_cone_flank_beside_shelf_holds_and_clear_posts() {
    let (w, mut h) = setup_base(20.0, 20.0, 20.0);
    h.execute(&w, AddTool::new(&w, "Taper10", taper_tool(10.0)).expect("taper10"));
    h.execute(&w, ImportDxf::from_bytes(&w, None, "cuts.dxf", lines_dxf(&[-0.05, 0.165]).as_bytes(), &DxfOptions::default()).expect("dxf"));
    add_and_gen(&w, &mut h, "F0", "Mill6", SrcRef::Stock, face_params(20.0, 12.0, 10.0, 5.0, 40.0));
    add_and_gen(&w, &mut h, "Shelf", "Mill6", SrcRef::Stock, slot_params([-9.0, -12.0], [-9.0, 12.0], 6.0, 12.0, 10.90, 0.0));
    add_and_gen(&w, &mut h, "FL", "Mill6", SrcRef::Stock, slot_params([-3.05, -12.0], [-3.05, 12.0], 6.0, 12.0, 10.0, 0.0));
    add_and_gen(&w, &mut h, "FR", "Mill6", SrcRef::Stock, slot_params([6.165, -12.0], [6.165, 12.0], 12.0, 12.0, 10.0, 0.0));
    add_and_gen(&w, &mut h, "V1", "Taper10", SrcRef::Entity("cuts".into()), trace_params(12.0, 10.0, 2.0));
    h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("s2"));
    h.execute(&w, AlignPartToSetup::turn(&w, "Setup2", [90.0, 0.0, 0.0], TurnPivot::WcsOrigin).expect("x90"));
    let cusp = 10.0 + 0.1075 / 5.0_f64.to_radians().tan();
    check_rapid(&w, &mut h, -cusp - (3.0 - 0.15), [0.0, -1.0, -8.0], true, "Case 1 deep=0.15");
    check_rapid(&w, &mut h, -cusp - (3.0 + 0.05), [0.0, -1.0, -8.0], false, "Case 1 clear=0.05");
}

#[test]
fn case2_thin_teeth_crossing_slanted_and_round_slots_and_tilts() {
    let (c20, s20) = (20.0_f64.to_radians().cos(), 20.0_f64.to_radians().sin());
    for (turn, half_w, ball, label) in [
        ([90.0, 0.0, 0.0], 0.04, false, "X90_008"),
        ([90.0, 20.0, 0.0], 0.02, false, "X90Y20_004"),
        ([75.0, 0.0, 0.0], 0.04, false, "X75_008"),
        ([90.0, 0.0, 0.0], 0.04, true, "X90_008_ball"),
    ] {
        let (box_xy, half, span) = if ball { (10.0, 3.0, 7.0) } else { (20.0, 10.0, 12.0) };
        let (w, mut h) = setup_base(box_xy, box_xy, 20.0);
        let tool = if ball { "BN6" } else { "Mill6" };
        if ball {
            h.execute(&w, AddTool::new(&w, "BN6", cat_tool("BN-0600")).expect("bn6"));
        }
        let fr = if ball { 3.0 } else { 0.0 };
        for (i, n) in [-(half + half_w), half + half_w].iter().enumerate() {
            let (px, py) = (0.0575 + n * c20, -n * s20);
            add_and_gen(&w, &mut h, &format!("S{i}"), tool, SrcRef::Stock, slot_params([px - 20.0 * s20, py - 20.0 * c20], [px + 20.0 * s20, py + 20.0 * c20], 2.0 * half, 20.0, 15.0, fr));
        }
        add_and_gen(&w, &mut h, "YB", tool, SrcRef::Stock, slot_params([-span, -(half + half_w)], [span, -(half + half_w)], 2.0 * half, 20.0, 15.0, fr));
        add_and_gen(&w, &mut h, "YT", tool, SrcRef::Stock, slot_params([-span, half + half_w], [span, half + half_w], 2.0 * half, 20.0, 15.0, fr));
        h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("s2"));
        h.execute(&w, AlignPartToSetup::turn(&w, "Setup2", turn, TurnPivot::WcsOrigin).expect("turn"));
        let (y_peak, hop) = if turn == [75.0, 0.0, 0.0] {
            (-20.0 * 75.0_f64.to_radians().sin(), 20.0 * 75.0_f64.to_radians().cos())
        } else {
            (-20.0, 0.0)
        };
        check_rapid(&w, &mut h, y_peak - (3.0 - 0.10), [hop, hop - 1.0, -8.0], true, &format!("{label} deep=0.10"));
        let clear = if turn == [75.0, 0.0, 0.0] { 1.5 } else { 0.05 };
        check_rapid(&w, &mut h, y_peak - (3.0 + clear), [hop, hop - 1.0, -8.0], false, &format!("{label} clear"));
    }
}

#[test]
fn case3_fine_cusps_under_quarter_cell_pitch() {
    let (w, mut h) = setup_base(20.0, 20.0, 20.0);
    h.execute(&w, AddTool::new(&w, "Taper40", taper_tool(40.0)).expect("taper40"));
    let xs: Vec<f64> = (0..=50).map(|i| -1.5 + 0.06 * f64::from(i)).collect();
    h.execute(&w, ImportDxf::from_bytes(&w, None, "cuts.dxf", lines_dxf(&xs).as_bytes(), &DxfOptions::default()).expect("dxf"));
    add_and_gen(&w, &mut h, "F0", "Mill6", SrcRef::Stock, face_params(20.0, 10.3, 10.0, 5.0, 40.0));
    add_and_gen(&w, &mut h, "FL", "Mill6", SrcRef::Stock, slot_params([-7.5, -12.0], [-7.5, 12.0], 12.0, 10.3, 10.0, 0.0));
    add_and_gen(&w, &mut h, "FR", "Mill6", SrcRef::Stock, slot_params([7.5, -12.0], [7.5, 12.0], 12.0, 10.3, 10.0, 0.0));
    add_and_gen(&w, &mut h, "V1", "Taper40", SrcRef::Entity("cuts".into()), trace_params(10.3, 10.0, 2.0));
    h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("s2"));
    h.execute(&w, AlignPartToSetup::turn(&w, "Setup2", [90.0, 0.0, 0.0], TurnPivot::WcsOrigin).expect("x90"));
    let cusp = 10.0 + 0.03 / 20.0_f64.to_radians().tan();
    check_rapid(&w, &mut h, -cusp - (3.0 - 0.04), [0.0, -1.0, -8.0], true, "Case 3 deep=0.04");
    check_rapid(&w, &mut h, -cusp - (3.0 + 0.05), [0.0, -1.0, -8.0], false, "Case 3 clear=0.05");
}

#[test]
fn thin_corner_post_under_vertical_30deg_turn_holds_rapid() {
    let (w, mut h) = setup_base(20.0, 20.0, 20.0);
    for (idx, n) in [-10.02_f64, 10.02].iter().enumerate() {
        add_and_gen(&w, &mut h, &format!("PX{idx}"), "Mill6", SrcRef::Stock, slot_params([*n, -12.0], [*n, 12.0], 20.0, 20.0, 10.0, 0.0));
    }
    add_and_gen(&w, &mut h, "PYB", "Mill6", SrcRef::Stock, slot_params([-12.0, -1.0], [12.0, -1.0], 20.0, 20.0, 10.0, 0.0));
    add_and_gen(&w, &mut h, "PYT", "Mill6", SrcRef::Stock, slot_params([-12.0, 19.04], [12.0, 19.04], 20.0, 20.0, 10.0, 0.0));
    h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("s2"));
    h.execute(&w, AlignPartToSetup::turn(&w, "Setup2", [0.0, 0.0, 30.0], TurnPivot::WcsOrigin).expect("turn30"));
    let yp = 9.04 * 30.0_f64.to_radians().cos();
    check_rapid(&w, &mut h, yp + (3.0 - 0.10), [15.0, 14.0, 10.0], true, "Case 4e deep=0.10");
    check_rapid(&w, &mut h, yp + (3.0 - 0.10), [20.05, 19.5, 10.0], false, "Case 4e clear over top");
    check_rapid(&w, &mut h, yp + (3.0 + 6.0), [15.0, 14.0, 10.0], false, "Case 4e clear past box");
}

#[test]
fn case5_holding_bounds_and_face_floor_on_cusped_sides() {
    let (w, mut h) = setup_base(80.0, 80.0, 30.0);
    h.execute(&w, AddTool::new(&w, "BN10", cat_tool("BN-1000")).expect("bn10"));
    h.execute(&w, AddTool::new(&w, "Mill12", cat_tool("EM-1200-2FL")).expect("em12"));
    for cx in (-42..=42).step_by(6) {
        add_and_gen(&w, &mut h, &format!("B{cx}"), "BN10", SrcRef::Stock, slot_params([f64::from(cx), -45.0], [f64::from(cx), 45.0], 10.0, 30.0, 25.0, 5.0));
    }
    h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("s2"));
    h.execute(&w, AlignPartToSetup::turn(&w, "Setup2", [90.0, 0.0, 0.0], TurnPivot::WcsOrigin).expect("x90"));
    let inc2 = setup_stock::incoming(&w, "Setup2").expect("inc2");
    assert!(inc2.min[1] <= -25.995, "Case 5 XY cusp incoming min.y={}, expected <= -26.0", inc2.min[1]);

    h.execute(&w, CreateSetup::new(&w, Some("Setup3"), Some("Setup1")).expect("s3"));
    h.execute(&w, AlignPartToSetup::turn(&w, "Setup3", [180.0, 0.0, 0.0], TurnPivot::WcsOrigin).expect("x180"));
    let inc3 = setup_stock::incoming(&w, "Setup3").expect("inc3");
    assert!(inc3.min[2] <= -25.995 && inc3.min[2] >= -26.05, "Case 5 Z cusp incoming min.z={}, expected ~ -26.0", inc3.min[2]);
    add_and_gen(&w, &mut h, "F_cusp", "Mill12", SrcRef::Stock, face_params(0.0, -25.97, 30.0, 8.0, 10.0));
}
