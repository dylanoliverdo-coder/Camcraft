//! Provenance: synthetic work inventory and conditional replay.
use super::*;
use crate::next::Sequence;
use serde_json::Value;

fn plate() -> Vec<Value> {
    let v: Vec<crate::operations::View> =
        serde_json::from_value(json!([{"axis":[0,0,1],"top":10,"bottom":0,"stock_top":12,
    "outer":true,"edge_count":4,"stations":[[10,10,10]]}]))
        .unwrap();
    let moves = crate::operations::expand(&v).unwrap();
    moves.as_array().unwrap().clone()
}

#[test]
fn face_removes_only_the_top_allowance() {
    let a = plate();
    assert_eq!(a[0]["kind"], "face");
    assert_eq!(a[0]["depth_mm"], 2.);
}
#[test]
fn outline_modes_are_alternatives() {
    let a = plate();
    assert_eq!(a[1]["pass"], "rough");
    assert_eq!(a[2]["pass"], "finish");
    assert_eq!(a[3]["pass"], "depth");
}
#[test]
fn edge_break_requires_a_note() {
    let a = plate();
    assert_eq!(a[4]["kind"], "deburr");
    assert!(a[4]["requires"].as_str().unwrap().contains("print"));
}
#[test]
fn spot_is_at_the_opening() {
    let a = plate();
    assert_eq!(a[5]["kind"], "spot");
    assert_eq!(a[5]["center_mm"], json!([10., 10., 10.]));
}

#[test]
fn confirmed_first_and_no_promotion_after_unknown() {
    let mut j = job();
    let flip = serde_json::to_value(&j.sides[1]).unwrap();
    j.sides.push(serde_json::from_value(flip).unwrap());
    let mut j = complete(j);
    j.sides[1].grip = None;
    j.sides[1].uses = 1000;
    let g = Graph::build(j, policy()).unwrap();
    let menu = g.options(State::default());
    assert_eq!(menu["options"][0]["status"], "confirmed");
    assert_eq!(menu["open"], 1);
    let s = g.pick(State::default(), Side(1)).unwrap();
    assert_eq!(g.why_not(s, Feature(2)).unwrap()["status"], "open");
    let s = g.pick(s, Feature(2)).unwrap();
    assert_eq!(g.why_not(s, Tool(3)).unwrap()["rule"], "corner");
    assert!(g.pick(s, Tool(3)).is_err());
}

fn sequence(rows: Value) -> Sequence {
    serde_json::from_value(json!({"donors":[["drill","tap"]],"cuts":rows})).unwrap()
}
#[test]
fn setup_break_does_not_assume_the_previous_blank() {
    let mut j = job();
    j.features[0].kind = "drill".into();
    j.features
        .push(serde_json::from_value(plate()[5].clone()).unwrap());
    j.features[3].center_mm = j.features[0].center_mm;
    j.tools.push(
        serde_json::from_value(json!({"label":"point","diameter_mm":4,"family":"Spot"})).unwrap(),
    );
    let g = Graph::build(j, policy()).unwrap();
    let rows = g
        .next_steps(sequence(json!([
            {"side":0,"kind":"drill","pieces":[0]},
            {"side":0,"kind":"spot","pieces":[3]},
            {"side":0,"kind":"spot","pieces":[3],"unlinked_setup":true}
        ])))
        .unwrap();
    assert_eq!(rows[1]["status"], "forbidden");
    assert_eq!(rows[2]["status"], "open");
    assert!(rows[2]["to_check"].to_string().contains("stock identity"));
}
#[test]
fn either_opening_requires_same_side_pilot_evidence() {
    let mut j = job();
    for f in &mut j.features[..2] {
        f.other_axes.push([0., 0., -1.]);
    }
    let g = Graph::build(j, policy()).unwrap();
    let r = g
        .next_steps(sequence(json!([
            {"side":1,"kind":"tap","pieces":[1]},
            {"side":1,"kind":"drill","pieces":[0]},
            {"side":1,"kind":"tap","pieces":[1]}
        ])))
        .unwrap();
    assert_eq!(r[0]["blocks"][0]["rule"], "pilot");
    assert_eq!(r[2]["status"], "open");
    assert!(r[2]["to_check"].to_string().contains("pilot entry side"));
}

#[test]
fn work_offsets_keep_separate_station_histories() {
    let mut j = job();
    j.features[0].kind = "drill".into();
    let g = Graph::build(j, policy()).unwrap();
    let r = g
        .next_steps(sequence(json!([
            {"stock_group":0,"side":0,"kind":"drill","pieces":[0]},
            {"stock_group":1,"side":0,"kind":"tap","pieces":[1]},
            {"stock_group":0,"side":0,"kind":"tap","pieces":[1]}
        ])))
        .unwrap();
    assert_eq!(r[1]["status"], "forbidden");
    assert_eq!(r[2]["status"], "open");
}
#[test]
fn partial_orbit_does_not_establish_a_pilot() {
    for full in [false, true] {
        let mut j = job();
        j.features.push(
            serde_json::from_value(
                json!({"axis":[0,0,1],"kind":"interpolate","label":"bore","center_mm":[0,0,1]}),
            )
            .unwrap(),
        );
        let g = Graph::build(j, policy()).unwrap();
        let r = g
            .next_steps(sequence(json!([
                {"side":0,"kind":"interpolate","pieces":[3],"center_cleared":full},
                {"side":0,"kind":"tap","pieces":[1]}
            ])))
            .unwrap();
        assert_eq!(r[1]["status"], if full { "open" } else { "forbidden" });
    }
}

#[test]
fn plan_preserves_checks_on_the_finished_plate() {
    let a = plate();
    let mut features = vec![
        a[0].clone(),
        a[1].clone(),
        a[5].clone(),
        json!({
          "kind":"drill","label":"drill through","axis":[0,0,1],"depth_mm":10,"center_mm":[10,10,10]
        }),
        a[2].clone(),
        a[4].clone(),
    ];
    for (i, f) in features.iter_mut().enumerate().skip(1) {
        f["needs"] = json!([i - 1]);
    }
    let tools = ["EndMill", "Spot", "Drill", "Taper"]
        .map(|family| json!({"family":family,"label":family,"diameter_mm":4}));
    let job=serde_json::from_value(json!({"source":"synthetic","sides":[{"label":"top","axis":[0,0,1]}],"features":features,"tools":tools})).unwrap();
    let g = Graph::build(job, policy()).unwrap();
    let mut picks = vec![Side(0)];
    for (i, t) in [0, 0, 1, 2, 0, 3].into_iter().enumerate() {
        picks.extend([Feature(i), Tool(t)]);
    }
    let (s, checks) = g.plan(&picks).unwrap();
    assert!(s.conditional && g.finished(s));
    assert!(checks[0]["to_check"].to_string().contains("grip"));
    assert!(checks[2]["to_check"].to_string().contains("holder"));
}

#[test]
fn common_next_is_the_default_even_if_the_longer_context_disagrees() {
    let mut j = job();
    let extra = plate();
    j.features
        .push(serde_json::from_value(extra[0].clone()).unwrap());
    j.features
        .push(serde_json::from_value(extra[1].clone()).unwrap());
    let g = Graph::build(j, policy()).unwrap();
    let rows=g.next_steps(serde_json::from_value(json!({
       "donors":[["face","outline","face"],["spot","outline","outline"],["pocket","outline","outline"]],
       "cuts":[{"side":0,"kind":"face","pieces":[3]},
          {"side":0,"kind":"outline","pieces":[4]},
          {"side":0,"kind":"face","pieces":[3]}]})).unwrap()).unwrap();
    assert_eq!(rows[2]["menu"][0], "outline");
    assert_eq!(rows[2]["similar"][0], "face");
    assert_eq!(rows[2]["rank"], 2);
    assert_eq!(rows[2]["similar_rank"], 1);
}

#[test]
fn flush_support_plane_cannot_reintroduce_facing() {
    for depth in [None, Some(0.5), Some(0.)] {
        let mut j = job();
        j.features
            .push(serde_json::from_value(plate()[0].clone()).unwrap());
        j.features[3].depth_mm = depth;
        let g = Graph::build(j, policy()).unwrap();
        let rows = g
            .next_steps(sequence(json!([{"side":0,"kind":"face","pieces":[3]}])))
            .unwrap();
        let state = g.pick(State::default(), Side(0)).unwrap();
        if depth == Some(0.) {
            assert_eq!(g.why_not(state, Feature(3)).unwrap()["rule"], "face_stock");
            assert!(!rows[0]["menu"].as_array().unwrap().contains(&json!("face")));
            assert!(g.pick(state, Feature(3)).is_err());
        } else {
            assert_eq!(rows[0]["status"], "open");
            assert!(g.pick(state, Feature(3)).is_ok());
        }
    }
}
