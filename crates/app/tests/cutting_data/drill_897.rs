//! #897: the drill cutting table - a Drill operation's tool (a twist
//! drill, a spot drill, a center drill) gets a spindle speed from the
//! cutting speed at its diameter and a feed from the feed per REVOLUTION,
//! clamped to a stated machine's spindle range, and Apply writes the feed
//! and the plunge feed with the tool's speed as one undoable step.
//!
//! Provenance: our own tests over our own conservative numbers; the
//! hand calculations are n = Vc*1000/(pi*D) and vf = f*n.
//! A submodule of the `cutting_data` suite.

use super::*;
use camcraft_app::cutting_hole;
use camcraft_app::tools::ToolKind;

fn drill(kind: ToolKind, d: f64, tm: Option<ToolMaterial>) -> Tool {
    let mut t = catalog_tool("DR-0600");
    t.kind = kind;
    t.diameter = d;
    t.shank_d = d;
    t.tool_material = tm;
    if kind == ToolKind::Tap {
        t.pitch = 1.0;
    }
    if kind == ToolKind::SpotDrill {
        t.tip_angle = 90.0;
        t.flute_len = 12.0;
    }
    if kind == ToolKind::CenterDrill {
        t.tip_angle = 60.0;
        t.tip_diameter = 2.0;
        t.width = 3.0;
        t.flute_len = 12.0;
    }
    t
}

fn doc(tool: Tool) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, "HT", tool).expect("tool"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    h.execute(&world, SetWorkMaterial::new(&world, Some(WorkMaterial::MildSteel)).expect("steel"));
    let params = camcraft_app::operation::seed_params(
        camcraft_app::operation::KindInfo::ALL.iter().position(|k| k.label == "Drill").expect("drill kind"),
    );
    h.execute(&world, CreateOperation::new(&world, "Drill1", "HT", SrcRef::Stock, params).expect("drill op"));
    (world, h)
}

fn rpm_at(vc: f64, d: f64) -> f64 {
    (vc * 1000.0 / (std::f64::consts::PI * d)).round()
}

#[test]
fn the_drill_feed_follows_the_diameter() {
    // Steel, HSS: Vc 25 m/min; f 0.04 at 3 mm, 0.07 at 6 mm, 0.12 at 12 mm.
    for (d, f) in [(3.0, 0.04), (6.0, 0.07), (12.0, 0.12)] {
        let (world, _h) = doc(drill(ToolKind::Drill, d, Some(ToolMaterial::Hss)));
        let s = cutting::suggest(&world, "Drill1").expect("a drill with a tool material and a material");
        assert_eq!(s.vc, 25.0);
        assert!((s.fz - f).abs() < 1e-12, "{d}: f {}", s.fz);
        assert_eq!(s.rpm, rpm_at(25.0, d), "{d}");
        assert_eq!(s.feed, (f * s.rpm).round(), "{d}");
        let hole = s.hole.expect("a drill suggestion is per revolution");
        assert_eq!((hole.diameter, hole.plunge_feed), (d, s.feed));
        assert!(s.turning.is_none() && s.thinning.is_none());
    }
    // Carbide runs faster and feeds a little lighter.
    let (world, _h) = doc(drill(ToolKind::Drill, 6.0, Some(ToolMaterial::Carbide)));
    let s = cutting::suggest(&world, "Drill1").expect("carbide");
    assert_eq!(s.vc, 80.0);
    assert!((s.fz - 0.07 * 0.8).abs() < 1e-12, "{}", s.fz);
}

#[test]
fn the_spot_drill_takes_a_lighter_feed_and_the_center_drill_reads_its_pilot() {
    let (world, _h) = doc(drill(ToolKind::SpotDrill, 6.0, Some(ToolMaterial::Hss)));
    let s = cutting::suggest(&world, "Drill1").expect("spot drill");
    assert!((s.fz - 0.07 * 0.8).abs() < 1e-12, "{}", s.fz);
    assert_eq!(s.rpm, rpm_at(25.0, 6.0));
    // The center drill: speed at the 6 mm body, feed at the 2 mm pilot.
    let (world, _h) = doc(drill(ToolKind::CenterDrill, 6.0, Some(ToolMaterial::Hss)));
    let s = cutting::suggest(&world, "Drill1").expect("center drill");
    assert_eq!(s.rpm, rpm_at(25.0, 6.0));
    assert!((s.fz - 0.025).abs() < 1e-12, "{}", s.fz);
    assert_eq!(s.hole.map(|h| h.diameter), Some(2.0));
    assert_eq!(cutting_hole::feed_diameter(&drill(ToolKind::Drill, 6.0, None)), 6.0);
}

#[test]
fn the_machines_spindle_range_holds_the_speed_and_the_feed_follows() {
    let (world, mut h) = doc(drill(ToolKind::Drill, 6.0, Some(ToolMaterial::Hss)));
    mount(&world, &mut h, Machine { model: "Slow".into(), spindle_max: Some(1000.0), ..Default::default() });
    let s = cutting::suggest(&world, "Drill1").expect("held");
    assert_eq!(s.rpm, 1000.0);
    assert_eq!(s.feed, 70.0, "f 0.07 x 1000 rpm");
    assert!(s.notes.iter().any(|n| n.contains("held to the machine's 1000")), "{:?}", s.notes);
    let (world, mut h) = doc(drill(ToolKind::Drill, 6.0, Some(ToolMaterial::Hss)));
    mount(&world, &mut h, Machine { model: "Fast".into(), spindle_min: Some(2000.0), ..Default::default() });
    let s = cutting::suggest(&world, "Drill1").expect("raised");
    assert_eq!(s.rpm, 2000.0);
    assert!(s.notes.iter().any(|n| n.contains("raised to the machine's minimum 2000")), "{:?}", s.notes);
}

#[test]
fn what_the_table_cannot_speak_for_is_named() {
    // No tool material stated.
    let (world, _h) = doc(drill(ToolKind::Drill, 6.0, None));
    let err = cutting::suggest(&world, "Drill1").expect_err("no tool material");
    assert!(err.contains("states no tool material"), "{err}");
    // No work material stated.
    let (world, mut h) = doc(drill(ToolKind::Drill, 6.0, Some(ToolMaterial::Hss)));
    h.execute(&world, SetWorkMaterial::new(&world, None).expect("clear"));
    let err = cutting::suggest(&world, "Drill1").expect_err("no material");
    assert!(err.contains("no workpiece material"), "{err}");
    // A tap is not tabulated (its feed is the pitch's).
    let (world, _h) = doc(drill(ToolKind::Tap, 6.0, Some(ToolMaterial::Hss)));
    let err = cutting::suggest(&world, "Drill1").expect_err("a tap");
    assert!(err.contains("does not speak for a tap"), "{err}");
    // The pure arithmetic refuses a diameter that is no number.
    let t = Tool { diameter: f64::NAN, ..drill(ToolKind::Drill, 6.0, Some(ToolMaterial::Hss)) };
    assert!(cutting_hole::compute("T", &t, ToolMaterial::Hss, WorkMaterial::MildSteel, None).is_err());
    assert!(cutting_hole::tabulated(ToolKind::Drill) && cutting_hole::tabulated(ToolKind::SpotDrill));
    assert!(cutting_hole::tabulated(ToolKind::CenterDrill) && !cutting_hole::tabulated(ToolKind::Tap));
    // The milling table's own `tabulated` still stands apart.
    assert!(!cutting::tabulated(ToolKind::Drill));
}

#[test]
fn apply_writes_the_feed_and_the_plunge_feed_and_the_tool_speed_as_one_undo() {
    let (world, mut h) = doc(drill(ToolKind::Drill, 6.0, Some(ToolMaterial::Hss)));
    let before = model::operation_of(&world, &model::find_by_name(&world, "Drill1").expect("op")).expect("params").params;
    let apply = ApplyCuttingData::new(&world, "Drill1").expect("a drill op takes the suggestion");
    let want = apply.suggestion().feed;
    h.execute(&world, apply);
    let after = model::operation_of(&world, &model::find_by_name(&world, "Drill1").expect("op")).expect("params").params;
    match &after {
        OpParams::Drill { feed, plunge_feed, .. } => assert_eq!((*feed, *plunge_feed), (want, want)),
        other => panic!("a drill: {other:?}"),
    }
    let tool = model::tool_of(&world, &model::find_by_name(&world, "HT").expect("tool")).expect("tool");
    assert_eq!(tool.rpm, rpm_at(25.0, 6.0));
    // Run twice: the second says it already runs the suggestion.
    let again = ApplyCuttingData::new(&world, "Drill1").map(|_| ()).expect_err("already applied");
    assert!(again.to_string().contains("already runs the suggestion"), "{again}");
    assert!(h.undo(&world));
    let back = model::operation_of(&world, &model::find_by_name(&world, "Drill1").expect("op")).expect("params").params;
    assert_eq!(back, before, "one undo takes the feed back");
}

#[test]
fn the_feed_is_held_to_the_machines_z_ceiling_not_its_x_and_y() {
    // Aluminium, HSS, 3 mm: 9549 rpm x 0.056 mm/rev = 535 mm/min. A drill feeds along Z.
    let axis = |n: &str, f: f64| AxisLimits { name: n.into(), feed: Some(f), ..Default::default() };
    let tool = |d| Tool { tool_material: Some(ToolMaterial::Hss), ..drill(ToolKind::Drill, d, Some(ToolMaterial::Hss)) };
    let machine = |axes| Machine { model: "Z-limited".into(), axes, ..Default::default() };
    let none = cutting_hole::compute("T", &tool(3.0), ToolMaterial::Hss, WorkMaterial::Aluminium6061, None).expect("free");
    assert_eq!((none.rpm, none.feed), (9549.0, 535.0));
    let z = machine(vec![axis("X", 2000.0), axis("Y", 2000.0), axis("Z", 500.0)]);
    let s = cutting_hole::compute("T", &tool(3.0), ToolMaterial::Hss, WorkMaterial::Aluminium6061, Some(&z)).expect("held");
    assert_eq!(s.feed, 500.0, "held to the Z ceiling");
    assert_eq!(s.hole.map(|h| h.plunge_feed), Some(500.0), "the plunge feed is held too");
    assert!(s.notes.iter().any(|n| n.contains("held to the machine's 500")), "{:?}", s.notes);
    // A machine that limits X and Y only does not hold a Z feed.
    let xy = machine(vec![axis("X", 100.0), axis("Y", 100.0)]);
    let s = cutting_hole::compute("T", &tool(3.0), ToolMaterial::Hss, WorkMaterial::Aluminium6061, Some(&xy)).expect("free");
    assert_eq!(s.feed, 535.0);
    // The by-reference reader the Feeds page asks.
    let p = camcraft_app::operation::seed_params(
        camcraft_app::operation::KindInfo::ALL.iter().position(|k| k.label == "Drill").expect("drill kind"),
    );
    assert!(matches!(cutting_hole::hole_feed(&p), Some(f) if f > 0.0));
    assert_eq!(cutting_hole::hole_feed(&slot_params()), None);
}
