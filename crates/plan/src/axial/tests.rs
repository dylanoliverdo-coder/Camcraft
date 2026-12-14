//! Provenance: synthetic section and standard-thread fixtures.
use super::*;
fn target() -> Bore {
    Bore {
        xy: [2., 3.],
        radius: 3.4,
        entry_z: 15.,
        floor_z: 2.5,
        through: false,
        stepped: false,
        recognized: true,
        mouth: false,
        floor: "really blind".into(),
    }
}
#[test]
fn require_actual_opening() {
    let mut h = target();
    h.stepped = true;
    let seat = Seat {
        xy: h.xy,
        diameter: 6.8,
        entry_z: h.entry_z,
        depth: 12.5,
    };
    assert!(seat.check(&[h.clone()]).is_err());
    h.mouth = true;
    h.floor = "opens partly".into();
    assert!(seat.check(&[h.clone()]).is_ok());
    assert!(seat.check(&[h.clone(), h.clone()]).is_err());
    h.entry_z -= 1.;
    assert!(seat.check(&[h]).is_err());
}
#[test]
fn never_round_across_finish_minimum() {
    assert!(pilot(7.9, [8., 8.013]).is_ok());
    for d in [8., 8.001, 8.0264, f64::NAN] {
        assert!(pilot(d, [8., 8.013]).is_err());
    }
}
fn request() -> Thread {
    Thread {
        callout: "M8x1.25-6H".into(),
        thread_depth: 10.,
        drill_depth: 12.5,
        pilot_limits: [6.7, 6.9],
        point_space_mm: Some(2.5),
        infeed: None,
        tap_lead: None,
        climb: None,
    }
}
fn pair() -> (Tool, Tool) {
    let mill = thread_mill::thread_mill(6., 1.25, 0., 12.5);
    let drill = Tool {
        kind: ToolKind::Drill,
        diameter: 6.8,
        shank_d: 6.8,
        flute_len: 25.,
        pitch: 0.,
        tip_angle: 180.,
        center_cutting: true,
        ..mill.clone()
    };
    (drill, mill)
}
#[test]
fn full_depth_after_quarter_lead() {
    let (d, m) = pair();
    let b = target();
    let j = request().recipe(&[&b], &d, &m).unwrap();
    assert_eq!(j["finish"]["holes"][0]["floor_z"], 4.6875);
    assert_eq!(j["relief_mm"], 2.5);
    assert_eq!(j["pilot"]["holes"][0]["floor_z"], 2.5);
}
#[test]
fn check_the_actual_tools_and_the_hole() {
    let (mut d, mut m) = pair();
    let mut b = target();
    let q = request();
    for angle in [118., 135., 140.] {
        d.tip_angle = angle;
        let j = q.recipe(&[&b], &d, &m).unwrap();
        let z = j["pilot"]["holes"][0]["floor_z"].as_f64().unwrap();
        assert!((z + 3.4 / (angle.to_radians() * 0.5).tan() - b.floor_z).abs() < 1e-9);
        for space in [Some(0.1), None] {
            let thin = Thread {
                point_space_mm: space,
                ..request()
            };
            assert!(thin.recipe(&[&b], &d, &m).unwrap_err().contains("pierce"));
        }
    }
    d.tip_angle = 180.;
    b.through = true;
    assert!(q.recipe(&[&b], &d, &m).is_err());
    b.through = false;
    m.pitch = 1.;
    assert!(q.recipe(&[&b], &d, &m).is_err());
    m.kind = ToolKind::Tap;
    let q = Thread {
        tap_lead: Some(3.),
        ..q
    };
    assert!(
        q.recipe(&[&b], &d, &m)
            .unwrap_err()
            .contains("tap lead exceeds relief")
    );
}
#[test]
fn class_must_match_series() {
    assert!(standard("10-32 UNF-2B").is_ok());
    assert!(standard("M6x1.0-6H").is_ok());
    for s in ["M6x1", "10-32 UNF-6H", "M5x0.8-2B", "M6x1-5H"] {
        assert!(standard(s).is_err());
    }
}

#[test]
fn real_rim_with_same_major() {
    let (d, m) = pair();
    let b = target();
    let j = request().recipe(&[&b], &d, &m).unwrap();
    let radius = j["finish"]["holes"][0]["radius"].as_f64().unwrap();
    assert_eq!(radius, b.radius);
    let correction = j["finish"]["depth_allowance"].as_f64().unwrap();
    assert!((correction - 0.076625).abs() < 1e-9);
    assert!((radius + ThreadForm::Iso60.depth(1.25, false) - correction - 4.).abs() < 1e-9);
}
#[test]
fn reamer_excess_stock() {
    assert!(pilot(1., [8., 8.013]).unwrap_err().contains("stock"));
    assert!(pilot(7.71, [8., 8.013]).is_err());
}
#[test]
fn left_and_coarse() {
    let (d, m) = pair();
    let b = target();
    for s in ["M8-6H-LH", "m8x1.25-6H lh"] {
        let q = Thread {
            callout: s.to_owned(),
            ..request()
        };
        let j = q.recipe(&[&b], &d, &m).unwrap();
        assert_eq!(j["finish"]["hand"], "left");
        assert_eq!(j["pitch_mm"], 1.25);
    }
    assert!(standard("10-32 unf-2b-lh").is_ok());
    assert!(standard("M8x1-6H").is_ok());
    assert!(standard("M8x-6H").is_err());
    assert!(standard("M8-6h").is_err());
    assert!(standard("M8-6H-RH-LH").is_err());
}
#[test]
fn exact_failed_fact() {
    let (d, mut m) = pair();
    let b = target();
    m.shank_len = 0.5;
    m.flute_len = 2.;
    assert!(
        request()
            .recipe(&[&b], &d, &m)
            .unwrap_err()
            .contains("reach is")
    );
    let seat = Seat {
        xy: b.xy,
        diameter: 6.8,
        entry_z: 15.,
        depth: 12.5,
    };
    assert!(seat.check(&[b]).unwrap_err().contains("side"));
}

#[test]
fn reaming_ceiling_is_explicit_and_boring_is_distinct() {
    assert!(check_pilot(7.69, [8., 8.02], Some(0.34)).is_ok());
    assert!(check_pilot(7.69, [8., 8.02], Some(f64::NAN)).is_err());
    assert!(check_pilot(1., [8., 8.02], None).is_ok());
    assert!(check_pilot(8., [8., 8.02], None).is_err());
}

#[test]
fn no_thread_grant_without_an_internal_print_row() {
    let (d, m) = pair();
    for text in ["", "M8", "M8-6g", "M8x1.25-6h", "M8-2B"] {
        let q = Thread {
            callout: text.into(),
            ..request()
        };
        assert!(q.recipe(&[&target()], &d, &m).is_err());
    }
}

#[test]
fn rounded_class_minimum_keeps_drill_and_reaches_major() {
    for (callout, diameter, pitch) in [
        ("10-32 UNF-2B", 3.9624, 25.4 / 32.),
        ("3/8-16 UNC-2B", 0.307 * 25.4, 25.4 / 16.),
        ("3/8-16 UNC-2B", 7.7982, 25.4 / 16.),
    ] {
        let mut req = request();
        req.callout = callout.into();
        req.pilot_limits = [diameter - 0.02, diameter + 0.02];
        let mut b = target();
        b.radius = diameter / 2.;
        let (mut drill, _) = pair();
        drill.diameter = diameter;
        drill.shank_d = diameter;
        let cutter = thread_mill::thread_mill(3., pitch, 0., 12.5);
        let j = req.recipe(&[&b], &drill, &cutter).unwrap();
        assert_eq!(j["pilot"]["holes"][0]["radius"], b.radius);
        assert_eq!(j["finish"]["depth_allowance"], 0.);
        let r = j["finish"]["holes"][0]["radius"].as_f64().unwrap();
        let h = ThreadForm::Iso60.depth(pitch, false);
        assert!((2. * (r + h) - j["major_mm"].as_f64().unwrap()).abs() < EPS);
        assert!(
            j["warning"]
                .as_str()
                .unwrap()
                .contains("gauge the first one")
        );
        drill.diameter -= 0.001;
        b.radius = drill.diameter / 2.;
        assert!(req.recipe(&[&b], &drill, &cutter).is_err());
    }
}

#[test]
fn a_bored_pilot_needs_full_coverage_and_the_same_print_fit() {
    let (mut pilot, form) = pair();
    let b = target();
    let recipe = |p: &Tool| request().recipe(&[&b], p, &form);
    assert_eq!(recipe(&pilot).unwrap()["pilot_kind"], "drill");
    pilot.kind = ToolKind::EndMill;
    pilot.tip_angle = 0.;
    pilot.diameter = 5.;
    pilot.shank_d = 5.;
    let j = recipe(&pilot).unwrap();
    assert_eq!(j["pilot_kind"], "bore");
    assert_eq!(j["pilot"]["holes"][0]["radius"], 3.4);
    assert!(
        recipe(&Tool {
            center_cutting: false,
            ..pilot.clone()
        })
        .is_err()
    );
    assert!(
        recipe(&Tool {
            corner_r: 0.2,
            ..pilot.clone()
        })
        .is_err()
    );
    assert!(
        recipe(&Tool {
            flute_len: 10.,
            ..pilot.clone()
        })
        .is_err()
    );
    for diameter in [3.4, 6.8, 8.] {
        assert!(
            recipe(&Tool {
                diameter,
                ..pilot.clone()
            })
            .is_err()
        );
    }
    // The matching epsilon may not admit a second target beyond the print.
    let mut narrow = request();
    narrow.pilot_limits = [6.8, 6.9];
    let mut small = b.clone();
    small.radius -= EPS / 4.;
    assert!(narrow.recipe(&[&b, &small], &pilot, &form).is_err());
    let mut outside = b.clone();
    outside.radius = 3.6;
    assert!(request().recipe(&[&outside], &pilot, &form).is_err());
}
