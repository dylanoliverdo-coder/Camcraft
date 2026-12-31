//! #897: the spot drill's and center drill's depth law, rules and outline.
//! Provenance: our own tests over cone trigonometry.

use super::*;
use crate::tools::catalog;

fn base(kind: ToolKind) -> Tool {
    let mut t = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog");
    t.kind = kind;
    t.diameter = 10.0;
    t.corner_r = 0.0;
    t.flute_len = 22.0;
    t
}

fn spot(angle: f64) -> Tool {
    Tool { tip_angle: angle, ..base(ToolKind::SpotDrill) }
}

fn center(angle: f64, pilot_d: f64, pilot_len: f64) -> Tool {
    Tool { tip_angle: angle, tip_diameter: pilot_d, width: pilot_len, ..base(ToolKind::CenterDrill) }
}

#[test]
fn a_spot_drills_depth_follows_its_point_angle() {
    // 90 degrees: the cone is as deep as it is wide in radius.
    assert!((spot_depth(&spot(90.0), 6.0).expect("90") - 3.0).abs() < 1e-12);
    // 120 degrees: radius / tan(60).
    assert!((spot_depth(&spot(120.0), 6.0).expect("120") - 3.0 / 3.0_f64.sqrt()).abs() < 1e-12);
    // 60 degrees: radius / tan(30), deeper than the 90 for the same mouth.
    assert!((spot_depth(&spot(60.0), 4.0).expect("60") - 2.0 * 3.0_f64.sqrt()).abs() < 1e-12);
}

#[test]
fn a_drills_point_reads_the_same_cone() {
    let drill = Tool { tip_angle: 118.0, ..base(ToolKind::Drill) };
    let want = 3.0 / (59.0_f64.to_radians()).tan();
    assert!((spot_depth(&drill, 6.0).expect("drill") - want).abs() < 1e-12);
}

#[test]
fn a_mouth_the_tool_cannot_cut_is_refused_by_name() {
    assert!(spot_depth(&spot(90.0), 10.5).is_err_and(|e| e.contains("wider")));
    assert!(spot_depth(&spot(90.0), 0.0).is_err_and(|e| e.contains("over 0")));
    assert!(spot_depth(&spot(90.0), f64::NAN).is_err());
    // A 20 degree point reaches 22 mm of depth at a 7.8 mm mouth.
    let sharp = Tool { diameter: 10.0, ..spot(20.0) };
    assert!(spot_depth(&sharp, 9.0).is_err_and(|e| e.contains("flute length")));
    assert!(spot_depth(&base(ToolKind::Tap), 4.0).is_err_and(|e| e.contains("use a spot drill or a drill")));
}

#[test]
fn a_center_drill_runs_its_pilot_then_its_cone() {
    let t = center(60.0, 2.0, 3.0);
    assert_eq!(t.why_not_sane(), None);
    // Mouth 6: pilot 3 mm, then 2 mm of radius at tan(30).
    let want = 3.0 + 2.0 / (30.0_f64.to_radians()).tan();
    assert!((spot_depth(&t, 6.0).expect("depth") - want).abs() < 1e-12);
    assert!((spot_depth(&t, 2.0).expect("pilot only") - 3.0).abs() < 1e-12);
    assert!(spot_depth(&t, 1.5).is_err_and(|e| e.contains("pilot")));
}

#[test]
fn the_kind_rules_name_the_broken_number() {
    assert_eq!(spot(90.0).why_not_sane(), None);
    assert!(spot(0.0).why_not_sane().is_some_and(|w| w.contains("point angle")));
    assert!(spot(180.0).why_not_sane().is_some());
    assert!(center(60.0, 0.0, 3.0).why_not_sane().is_some_and(|w| w.contains("pilot diameter")));
    assert!(center(60.0, 10.0, 3.0).why_not_sane().is_some_and(|w| w.contains("pilot diameter")));
    assert!(center(60.0, 2.0, 0.0).why_not_sane().is_some_and(|w| w.contains("pilot length")));
    assert!(center(60.0, 2.0, 22.0).why_not_sane().is_some_and(|w| w.contains("pilot length")));
    assert!(center(0.0, 2.0, 3.0).why_not_sane().is_some_and(|w| w.contains("cone angle")));
    // A spot drill states no tip diameter; the shared tip rule says so.
    assert!(Tool { tip_diameter: 2.0, ..spot(90.0) }.why_not_sane().is_some());
}

#[test]
fn the_profiles_draw_the_point_and_the_pilot() {
    let p = spot(90.0).profile();
    assert_eq!(p[0], (0.0, 0.0));
    assert!((p[1].0 - 5.0).abs() < 1e-9 && (p[1].1 - 5.0).abs() < 1e-9, "a 90 degree point meets r at z = r: {p:?}");
    let c = center(60.0, 2.0, 3.0).profile();
    assert_eq!((c[0], c[1], c[2]), ((0.0, 0.0), (0.0, 1.0), (3.0, 1.0)), "{c:?}");
    assert!((c[3].0 - (3.0 + 4.0 / (30.0_f64.to_radians()).tan())).abs() < 1e-9 && c[3].1 == 5.0, "{c:?}");
    assert!(c.windows(2).all(|w| w[1].0 >= w[0].0), "z never runs back: {c:?}");
}

#[test]
fn a_center_drill_is_refused_a_hole_cycle_a_spot_drill_is_not() {
    assert!(cycle_refusal(&center(60.0, 2.0, 3.0)).is_some_and(|w| w.contains("pilot")));
    assert_eq!(cycle_refusal(&spot(90.0)), None);
}

#[test]
fn the_catalog_reader_names_the_two_kind_words() {
    let row = |name: &str, def: &str| format!(r#"{{"name":"{name}","definition":{def}}}"#);
    let common = r#""diameter":6,"corner_r":0,"flute_len":12,"shank_d":6,"shank_len":40,"holder_d":44,"holder_len":35,"material_group":"aluminum","rpm":8000,"feed":300"#;
    let spot = format!(r#"{{"kind":"spot_drill","tip_angle":90,{common}}}"#);
    let cd = format!(r#"{{"kind":"center_drill","tip_angle":60,"tip_diameter":2,"width":3,{common}}}"#);
    let text = format!(r#"{{"format":"camcraft-tools","version":1,"tools":[{},{}]}}"#, row("SD", &spot), row("CD", &cd));
    let tools = crate::catalog_asset::parse_catalog(&text).expect("the two kind words read");
    assert_eq!(tools[0].1.kind, ToolKind::SpotDrill);
    assert_eq!(tools[1].1.kind, ToolKind::CenterDrill);
}

#[test]
fn a_tool_with_a_nan_size_is_refused_not_passed() {
    let t = Tool { flute_len: f64::NAN, ..spot(90.0) };
    assert!(spot_depth(&t, 3.0).is_err_and(|e| e.contains("flute length")));
    let t = Tool { diameter: f64::NAN, ..spot(90.0) };
    assert!(spot_depth(&t, 3.0).is_err_and(|e| e.contains("wider")));
}

/// #897 review: one flat-drill rule at the 180 band. A drill in the band
/// is flat and does not spot to a diameter; a spot drill in the band is
/// refused as a tool. Just outside the band, both kinds are a point.
#[test]
fn the_flat_drill_band_is_one_rule_for_both_kinds() {
    use crate::tool_sanity::FLAT_DRILL_ANGLE_TOL;
    for a in [180.0, 180.0 - 1e-10, 180.0 - FLAT_DRILL_ANGLE_TOL] {
        let drill = Tool { tip_angle: a, ..base(ToolKind::Drill) };
        assert!(drill.is_flat_drill(), "drill at {a}");
        assert!(spot_depth(&drill, 4.0).is_err_and(|e| e.contains("flat-bottom")), "drill at {a}");
        assert!(spot(a).why_not_sane().is_some_and(|w| w.contains("degrees")), "spot drill at {a}");
        assert!(spot_depth(&spot(a), 4.0).is_err(), "spot drill at {a}");
    }
    let edge = 180.0 - 2.0 * FLAT_DRILL_ANGLE_TOL;
    let drill = Tool { tip_angle: edge, ..base(ToolKind::Drill) };
    assert!(!drill.is_flat_drill() && spot_depth(&drill, 4.0).is_ok(), "drill at {edge}");
    assert_eq!(spot(edge).why_not_sane(), None, "spot drill at {edge}");
    assert!(spot_depth(&spot(edge), 4.0).is_ok(), "spot drill at {edge}");
    assert!(spot(edge - 10.0 * FLAT_DRILL_ANGLE_TOL).why_not_sane().is_none());
}
