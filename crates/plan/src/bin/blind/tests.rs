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
 callouts:vec![],point_space_mm:None,stock:[50.0,40.0,15.],metal:"aluminum".into(),bounds:[-25.0,-20.0,0.0,25.0,20.0,15.],faces,cones:vec![],census:vec![],_pockets:vec![],chains:vec![json!({"closed":true,"id":"edge","bounds":{"min":[-25.,-20.,0.],"max":[25.,20.,0.]}})],
 drawing:"MILLIMETERS)\nTAG\nSIDE\nCALLOUT / LIMITS\nH1\nTOP\nDIA 6.00 +/-0.05 THRU\nCR\nALL\n4X OUTER CORNER R5.00\nHOLE CENTERS (X FROM DATUM C, Y FROM DATUM B)\nH1 (25.00,20.00)".into(),
 general:".X +/-0.25 .XX +/-0.13".into(),
 controls:Controls{jaw_span_mm:Some(60.),jaw_opening_mm:Some(45.),grip:4.0,parallel_width:1.5,overlap:0.2,relief:2.5,ream_stock:0.15,tip_band:0.5,slot_step:3.0,slot_fraction:0.3},
 tools:vec![json!({"source":"shop list","inventory_ref":"mock bin","name":"pilot","definition":{"kind":"drill","diameter":6.0,"tip_angle":180.0,"flute_len":20.0,"feed":100.,"rpm":1000.,"material_group":"aluminum","center_cutting":true}}),json!({"source":"shop list","inventory_ref":"mock bin","name":"Long outside","definition":{"kind":"end_mill","diameter":8.0,"corner_r":0.0,"flute_len":30.0,"feed":100.,"rpm":1000.,"material_group":"aluminum","center_cutting":true}})]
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
        ("6.00", "6.16"),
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
    t.tools.push(json!({"source":"shop list","inventory_ref":"mock bin","name":"small","definition":{"kind":"taper","tip_angle":90.0,"corner_r":0.0,"diameter":10.0,"flute_len":8.,"feed":100.,"rpm":1000.,"material_group":"aluminum","center_cutting":false}}));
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
    t.tools[0]["definition"]["tip_angle"] = json!(181.);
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
    assert!(plan(t).is_ok());
}

#[test]
fn drill_uses_point_and_no_centre_flag_but_requires_flute() {
    for angle in [118., 135., 140.] {
        let mut t = plate();
        t.tools[0]["definition"]["tip_angle"] = json!(angle);
        t.tools[0]["definition"]
            .as_object_mut()
            .unwrap()
            .remove("center_cutting");
        let j = plan(t).unwrap();
        assert!(j["buy"].as_array().unwrap().is_empty());
        assert!(j["front"][1]["params"]["holes"][0]["through"] == true);
        let mut t = plate();
        t.tools[0]["definition"]["tip_angle"] = json!(angle);
        t.tools[0]["definition"]["flute_len"] = json!(15.);
        assert!(plan(t).unwrap_err().contains("reach"));
    }
}
#[test]
fn published_drill_is_a_purchase_never_inventory() {
    let mut t = plate();
    t.tools[0]["source"] = json!("maker");
    t.tools[0]["maker"] = json!("fixture");
    t.tools[0]["number"] = json!("example");
    t.tools[0]["page"] = json!("https://example.invalid/product");
    t.tools[0]["cut_data_page"] = json!("https://example.invalid/feeds");
    let j = plan(t).unwrap();
    assert_eq!(j["buy"].as_array().unwrap().len(), 1);
    assert_eq!(j["buy"][0]["number"], "example");
    let mut t = plate();
    t.tools[0]["source"] = json!("maker");
    assert!(plan(t).unwrap_err().contains("maker"));
}
#[test]
fn unknown_source_and_conflicting_fixture_stop() {
    let mut t = plate();
    t.tools[0]["source"] = json!("tool list");
    assert!(plan(t).unwrap_err().contains("source"));
    let mut t = plate();
    t.controls.parallel_width = 17.;
    assert!(plan(t).unwrap_err().contains("parallel"));
}

#[test]
fn bore_when_no_drill_and_aim_at_print_middle() {
    let mut t = plate();
    t.drawing = t.drawing.replace("6.00 +/-0.05", "6.08 +/-0.05");
    t.tools[0] = json!({"name":"mill","source":"shop list","inventory_ref":"fixture",
        "definition":{"kind":"end_mill","diameter":4.,"material_group":"aluminum","corner_r":0.,"flute_len":25.,"rpm":1000.,"feed":100.,"center_cutting":true}});
    let j = plan(t).unwrap();
    assert_eq!(j["front"][1]["kind"], "bore");
    assert_eq!(j["front"][1]["params"]["holes"][0]["radius"], 3.04);
}

#[test]
fn indexed_print_uses_solid_position_and_refuses_two_sources() {
    let mut t = plate();
    t.callouts=serde_json::from_value(json!([
 {"tag":"CR","text":"OUTER CORNER R5.00","back":false,"mm_per_unit":1.,"quantity":4,"general":[]},
 {"tag":"a","text":"DIA 6.00 +/-0.05 THRU","back":false,"mm_per_unit":1.,"quantity":1,"general":[],"cylinders":[0]}
 ])).unwrap();
    assert!(drawing::rows(&t).is_err());
    t.drawing.clear();
    assert_eq!(
        plan(t).unwrap()["front"][1]["params"]["holes"][0]["xy"],
        json!([0., 0.])
    );
}
#[test]
fn jaw_span_must_cover_stock() {
    let mut t = plate();
    t.controls.jaw_span_mm = Some(45.);
    assert!(plan(t).unwrap_err().contains("jaw span"));
}

#[test]
fn nearest_measured_drill_inside_print_not_a_name_guess() {
    let mut t = plate();
    t.tools[0]["definition"]["diameter"] = json!(5.98);
    let mut short = t.tools[0].clone();
    short["name"] = json!("short");
    short["definition"]["diameter"] = json!(6.);
    short["definition"]["flute_len"] = json!(3.);
    t.tools.push(short);
    let p = plan(t).unwrap();
    assert_eq!(p["front"][1]["tool"], "pilot");
    assert_eq!(p["front"][1]["params"]["holes"][0]["radius"], 2.99);
}

#[test]
fn shared_purchase_for_pocket_and_outside_uses_real_identity_once() {
    let mut t = plate();
    let mill = &mut t.tools[1];
    mill["name"] = json!("bench three flute");
    mill["source"] = json!("maker");
    mill["maker"] = json!("mock");
    mill["number"] = json!("example");
    mill["page"] = json!("https://example.invalid/item");
    mill["cut_data_page"] = json!("https://example.invalid/data");
    let mut p = Plan::default();
    p.front
        .push(json!({"kind":"contour","tool":"Long outside","params":{"bottom_z":4.}}));
    p.front.push(json!({"pocket":[-8.,-8.,8.,8.,6.]}));
    p.front.push(
        json!({"kind":"bore","tool":"Long outside","params":{"holes":[hole(0.,0.,12.,10.,6.)]}}),
    );
    t.assign_mills(&mut p).unwrap();
    assert!(p.front.iter().all(|op| op["tool"] == "bench three flute"));
    assert_eq!(t.validate_tools(&p).unwrap().len(), 1);
}
