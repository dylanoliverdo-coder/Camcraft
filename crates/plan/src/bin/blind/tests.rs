//! Provenance: made-up plate with one through bore and four corner rounds.
use super::*;
fn plate() -> Input {
    let mut faces = vec![[0.0, 0.0, 3.0, 0.0, 15.0, TAU, -3.0, -3.0, 3.0, 3.]];
    for x in [-20.0, 20.] {
        for y in [-15.0, 15.] {
            faces.push([x, y, 5.0, 0.0, 15.0, FRAC_PI_2, 0.0, 0.0, 0.0, 0.]);
        }
    }
    Input{
 stock:[50.0,40.0,15.],metal:"aluminum".into(),bounds:[-25.0,-20.0,0.0,25.0,20.0,15.],faces,cones:vec![],census:vec![],_pockets:vec![],chains:vec![json!({"closed":true,"id":"edge","bounds":{"min":[-25.,-20.,0.],"max":[25.,20.,0.]}})],
 drawing:"MILLIMETERS)\nTAG\nSIDE\nCALLOUT / LIMITS\nH1\nTOP\nDIA 6.00 +/-0.05 THRU\nCR\nALL\n4X OUTER CORNER R5.00\nHOLE CENTERS (X FROM DATUM C, Y FROM DATUM B)\nH1 (25.00,20.00)".into(),
 general:".X +/-0.25 .XX +/-0.13".into(),
 controls:Controls{grip:4.0,parallel_width:1.5,overlap:0.2,relief:2.5,ream_stock:0.15,tip_band:0.5,slot_step:3.0,slot_fraction:0.3},
 tools:vec![json!({"source":"tool list","name":"pilot","definition":{"kind":"drill","diameter":6.0,"tip_angle":180.0,"flute_len":20.0,"feed":100.,"center_cutting":true}}),json!({"source":"tool list","name":"Long outside","definition":{"kind":"end_mill","diameter":8.0,"corner_r":0.0,"flute_len":30.0,"feed":100.,"center_cutting":true}})]
 }
}
#[test]
fn two_grips_share_the_boundary() {
    let j = plan(plate()).unwrap();
    assert_eq!(j["front"][1]["tool"], "pilot");
    assert_eq!(j["front"][0]["params"]["bottom_z"], 7.4);
    assert_eq!(j["back"][0]["params"]["bottom_z"], 7.4);
    assert_eq!(j["fixture"]["grip"], 4.0);
}
#[test]
fn disagreement_or_missing_evidence_stops() {
    for (word, other) in [
        ("25.00", "24.98"),
        ("6.00", "6.03"),
        ("TOP", "BACK"),
        ("H1 (", "H3 ("),
        ("DIA", "2X DIA"),
        ("R5", "R4"),
        ("MILLIMETERS", "UNSET"),
    ] {
        let mut t = plate();
        t.drawing = t.drawing.replace(word, other);
        assert!(plan(t).is_err(), "{word}");
    }
    let mut t = plate();
    t.controls.grip = 8.;
    assert!(plan(t).is_err());
    let mut t = plate();
    t.tools.clear();
    assert!(plan(t).is_err());
    let mut t = plate();
    t.faces[0][3] = 1.;
    assert!(plan(t).is_err());
}
#[test]
fn unilateral_fit_is_not_relaxed_for_display_rounding() {
    let mut t = plate();
    t.drawing = t
        .drawing
        .replace("6.00 +/-0.05 THRU", "6.001 +0.013/-0 REAM THRU");
    assert!(plan(t).is_err());
}
fn seat(angle: f64) -> Input {
    let mut t = plate();
    let z = 15. - 3. / (angle.to_radians() * 0.5).tan();
    t.drawing = t.drawing.replace(
        "6.00 +/-0.05 THRU",
        &format!("6.00 THRU, CSINK DIA 12.00 x {angle} DEG"),
    );
    t.faces[0][4] = z;
    t.cones.push([0., 0., z, 15., 12., angle]);
    t.chains
        .push(json!({"bounds":{"min":[-3.,-3.,z],"max":[3.,3.,z]},"closed":true,"id":"loop"}));
    t.tools.push(json!({"source":"tool list","name":"small","definition":{"kind":"taper","tip_angle":90.0,"corner_r":0.0,"diameter":10.0,"flute_len":8.,"feed":100.,"center_cutting":false}}));
    t
}
#[test]
fn orbit_a_smaller_matching_cone_at_the_pilot_edge() {
    let j = plan(seat(90.)).unwrap();
    let c = &j["front"][2];
    assert_eq!(c["tool"], "small");
    assert_eq!(c["params"]["top_z"], 15.);
    assert_eq!(c["params"]["width"], 3.);
    assert_eq!(c["picks"][0]["id"], "loop");
    let mut bad = seat(90.);
    bad.cones[0][5] = 82.;
    assert!(plan(bad).is_err());
}
#[test]
fn no_wrong_flank_or_unusable_band() {
    let mut short = seat(90.);
    short.tools.last_mut().unwrap()["definition"]["diameter"] = json!(7.);
    for p in [short, seat(82.)] {
        let j = plan(p).unwrap();
        assert_eq!(j["front"].as_array().unwrap().len(), 2);
        assert_eq!(j["questions"].as_array().unwrap().len(), 1);
    }
}

#[test]
fn name_alone_is_not_a_profile() {
    let mut t = plate();
    t.tools[0]["definition"]["tip_angle"] = json!(118.);
    assert!(plan(t).is_err());
    let mut t = plate();
    t.tools[1]["definition"]["corner_r"] = json!(1.);
    assert!(plan(t).is_err());
}

#[test]
fn unknown_cut_data_or_wrong_drill_stops_before_generation() {
    for field in ["feed", "flute_len", "center_cutting"] {
        let mut t = plate();
        t.tools[1]["definition"]
            .as_object_mut()
            .unwrap()
            .remove(field);
        assert!(plan(t).unwrap_err().contains(field));
    }
    let mut t = plate();
    t.tools[0]["definition"]["diameter"] = json!(6.1);
    assert!(plan(t).unwrap_err().contains("6.0000 mm drill"));
    let mut t = plate();
    t.tools.remove(0);
    assert!(plan(t).unwrap_err().contains("missing 6.0000 mm drill"));
}

#[test]
fn a_label_is_not_an_authoritative_cutting_record() {
    let mut t = plate();
    t.tools[1]["source"] = json!("benchmark");
    assert!(plan(t).unwrap_err().contains("source"));
    let mut t = plate();
    t.tools[0]["definition"]["center_cutting"] = json!(false);
    assert!(plan(t).unwrap_err().contains("centre"));
}
