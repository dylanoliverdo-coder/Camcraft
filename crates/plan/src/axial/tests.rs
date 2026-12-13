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
    d.tip_angle = 118.;
    assert!(q.recipe(&[&b], &d, &m).is_err());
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
