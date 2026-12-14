use super::*;

fn facts() -> Value {
    json!({"box":[0,0,-12,20,20,0],"stock":[20,20,13],"setup_stock":{"min":[0,0,-12],"max":[20,20,1]},
        "held":true,"metal":"alloy","metal_source":"test","breakout":0.5,"point_room":[2.0/59_f64.to_radians().tan()],
        "census":[{"xy":[10,10],"radius":2,"entry_z":0,"floor_z":-6,"through":false,"stepped":false,
            "recognized":true,"floor":"really blind","mouth":false}],
        "cutters":[{"source":"standard","name":"drill","kind":"drill","diameter":4,"angle":118,"flutes":2,"vc":20,
            "fz":0.02,"data":"example","material":"alloy","centre":true,"flute":22}],
        "metric_mills":[],"bore_step":1})
}
fn run(j: Value) -> Value {
    plan(serde_json::from_value(j).unwrap())
}
#[test]
fn no_breakout_on_blind() {
    let out = run(facts());
    if let Some(moves) = out["planned"][0]["moves"].as_array() {
        assert!(
            moves.iter().all(
                |m| m["to"][2].as_f64().unwrap() >= -6. - 2. / 59_f64.to_radians().tan() - 1e-8
            )
        );
    } else {
        assert!(out["planned"].as_array().unwrap().is_empty());
    }
}
#[test]
fn held_boolean_cannot_prove_through_clearance() {
    let mut j = facts();
    j["census"][0]["through"] = json!(true);
    assert!(run(j)["planned"].as_array().unwrap().is_empty());
}
#[test]
fn no_missing_flute_or_unprepared_stock() {
    let mut j = facts();
    j["cutters"][0]["flute"] = Value::Null;
    assert!(run(j)["planned"].as_array().unwrap().is_empty());
}

fn job() -> Value {
    let q = json!([0.0, 0.0, 0.0, 1.0]);
    let pose = json!({"pos":[0,0,0],"rot":q});
    json!({"action":"travel","setup":{"active":"Setup1","name":"Setup1","census":"Setup1","side":"+Z","placed_side":"+Z","held":true,
 "stock":{"min":[0,0,-16],"max":[20,20,1]},"sizes":[20,20,17],"pose":pose,"snapshot":pose,"inside":true,"mode":"flush","faced":true,
 "fixtures":[{"translation":[10,20,-24],"rotation":q,"fixture":{"setup":"Setup1","vise":{"opening":20,"max_opening":35,"jaw_height":11}}},
 {"translation":[10,10,-24],"rotation":q,"fixture":{"setup":"Setup1","accessory":{"kind":"parallels","spacing":14,"thickness":3,"height":8,"length":25}}}]},
 "rows":[{"xy":[10,10],"entry":0,"floor":-6,"diameter":4,"flute":15,"through":false,"section":"really blind",
 "point_allowed":true,"pad":true,"angle":118,"air":0,"kind":"drill","breakout":0}]})
}
#[test]
fn blind_diameter_stops_exactly_at_depth() {
    let j = job();
    let r = run(j.clone());
    assert!(
        (r["rows"][0]["floor_z"].as_f64().unwrap() + 6. + 2. / 59_f64.to_radians().tan()).abs()
            < 1e-8
    );
    for field in ["pad", "point_allowed"] {
        let mut v = j.clone();
        v["rows"][0][field] = json!(false);
        assert!(run(v)["rows"][0]["tip"].is_null());
    }
}
#[test]
fn air_partial_and_declared_are_distinct() {
    let mut j = job();
    let h = &mut j["rows"][0];
    h["section"] = json!("opens below");
    h["air"] = json!(4);
    h["breakout"] = json!(1);
    assert!(run(j.clone())["rows"][0]["floor_z"].as_f64().unwrap() < -8.);
    j["rows"][0]["through"] = json!(true);
    let r = run(j.clone());
    assert_eq!(r["rows"][0]["floor_z"], -6.0);
    assert!(r["rows"][0]["tip"].as_f64().unwrap() < -8.);
    for (key, value) in [
        ("floor", json!(-11)),
        ("air", json!(1)),
        ("section", json!("opens partly")),
        ("flute", json!(8)),
    ] {
        let mut v = j.clone();
        v["rows"][0][key] = value;
        assert!(run(v)["rows"][0]["tip"].is_null());
    }
}
#[test]
fn stale_pose_unfaced_top_or_moved_fixture_stops() {
    for (key, value) in [
        ("faced", json!(false)),
        ("side", json!("-Z")),
        ("census", json!("Setup2")),
        ("fixtures", json!([])),
    ] {
        let mut j = job();
        j["setup"][key] = value;
        assert!(run(j)["question"].is_string());
    }
    let mut v = job();
    v["setup"]["snapshot"]["pos"][0] = json!(0.1);
    assert!(run(v)["question"].is_string());
    let mut v = job();
    v["setup"]["fixtures"][1]["translation"][2] = json!(-23);
    assert!(run(v)["question"].is_string());
}
#[test]
fn stock_drill_in_band_and_nearest_smaller_pilot() {
    let mut j = json!({"action":"offer","tools":[{"name":"A","kind":"drill","d":4.04,"flute":18,"source":"test"},
 {"name":"B","kind":"drill","d":3.95,"flute":18,"source":"test"},{"name":"C","kind":"drill","d":3.98,"flute":18,"source":"test"}],
 "targets":[{"d":4.0,"reach":8,"band":[4,4.05],"flat":false}]});
    assert_eq!(run(j.clone())["planned"][0]["tool"], "A");
    j["targets"][0]["pilot"] = json!(true);
    assert_eq!(run(j.clone())["planned"][0]["tool"], "C");
    j["targets"][0]["reach"] = json!(25);
    j["targets"]
        .as_array_mut()
        .unwrap()
        .extend([json!({"d":4.0,"reach":25,"band":[4,4.05],"flat":false,"pilot":true})]);
    let r = run(j);
    assert_eq!(r["buy"][0]["holes"], 2);
    assert!(r["planned"].as_array().unwrap().is_empty());
}

#[test]
fn exact_project_quaternion_over_display_precision() {
    let mut v = job();
    let half = std::f64::consts::FRAC_1_SQRT_2;
    v["setup"]["pose"]["rot"] = json!([0., 0., 0.7071067812, 0.7071067812]);
    v["setup"]["snapshot"]["rot"] = json!([0., 0., half, half]);
    assert!(run(v.clone())["rows"][0]["tip"].is_number());
    v["setup"]["snapshot"]["rot"] = json!([0., 0., 0.7071067812, 0.7071067812]);
    assert!(run(v)["question"].is_string());
}

#[test]
fn do_not_infer_a_length_from_the_requested_depth() {
    let q = json!({"action":"offer","targets":[{"d":4,"reach":10,"flat":false}],
 "tools":[{"name":"D","kind":"drill","d":4,"source":"size list"}]});
    let out = run(q);
    assert!(out["planned"].as_array().unwrap().is_empty());
    assert_eq!(out["buy"][0]["assumed"], true);
}
#[test]
fn carrier_and_side_ambiguity_are_not_air() {
    let mut v = job();
    v["setup"]["mode"] = json!("carrier");
    v["rows"][0]["floor"] = json!(-8);
    assert!(run(v)["rows"][0]["tip"].is_null());
    let mut v = job();
    v["setup"]["side"] = json!("-Z");
    v["setup"]["placed_side"] = json!("-Z");
    assert!(run(v)["question"].is_string());
}
#[test]
fn flat_seats_only_get_fitting_mills() {
    let mut v = json!({"action":"offer","targets":[{"d":5,"reach":5,"flat":true}],
 "tools":[{"name":"D","kind":"drill","d":5,"flute":10,"source":"test"},
 {"name":"M","kind":"bore","d":4,"flute":10,"source":"test"}]});
    assert_eq!(run(v.clone())["planned"][0]["tool"], "M");
    v["tools"][1]["d"] = json!(4.5);
    assert_eq!(run(v)["planned"], json!([]));
}

#[test]
fn through_gap_depends_on_both_bars_and_vise_floor() {
    let mut j = job();
    j["setup"]["fixtures"][0]["fixture"]["vise"]["jaw_width"] = json!(25.);
    j["setup"]["fixtures"][0]["fixture"]["vise"]["jaw_thickness"] = json!(3.);
    let h = &mut j["rows"][0];
    h["section"] = json!("opens below");
    h["through"] = json!(true);
    h["floor"] = json!(-16.);
    h["air"] = json!(10.);
    h["breakout"] = json!(1.);
    h["flute"] = json!(24.);
    assert!(run(j.clone())["rows"][0]["tip"].is_number());
    for y in [5., 15.] {
        j["rows"][0]["xy"] = json!([10., y]);
        assert!(run(j.clone())["rows"][0]["tip"].is_null());
    }
    j["rows"][0]["xy"] = json!([10., 10.]);
    j["rows"][0]["angle"] = json!(20.);
    assert!(run(j)["rows"][0]["tip"].is_null());
}

#[test]
fn through_breakout_preserves_carrier_grip() {
    let mut j = job();
    j["setup"]["mode"] = json!("carrier");
    j["setup"]["fixtures"][0]["fixture"]["vise"]["jaw_width"] = json!(25.);
    j["setup"]["fixtures"][0]["fixture"]["vise"]["jaw_thickness"] = json!(3.);
    let h = &mut j["rows"][0];
    h["section"] = json!("opens below");
    h["through"] = json!(true);
    h["floor"] = json!(-8.);
    h["air"] = json!(10.);
    h["breakout"] = json!(1.);
    h["flute"] = json!(25.);
    assert!(run(j.clone())["rows"][0]["tip"].is_number());
    j["rows"][0]["angle"] = json!(45.);
    assert!(run(j)["rows"][0]["tip"].is_null());
}
