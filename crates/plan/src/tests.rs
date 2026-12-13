//! Provenance: synthetic process choices; no shop or job records.
use crate::{
    Graph, Job,
    Pick::{self, *},
    Policy, State,
};
use serde_json::json;

fn policy() -> Policy {
    let mut p: Policy = serde_json::from_str(include_str!("../rules.json")).unwrap();
    p.shared=Some(serde_json::from_value(json!({"schema":"hole-rules/1","source":"synthetic","nominal_is_limit":false,"priority":["explicit_limits","general_tolerance","unknown"],"tool_rounding_units":0.5,"no_print_note":"synthetic","axis_line_epsilon_in":0.00003937007874015748,"axis_line_epsilon_mm":0.001})).unwrap());
    p.vise.parallels.confirmed = true;
    p
}
fn job() -> Job {
    serde_json::from_value(json!({
    "source":"synthetic millimetre fixture",
    "sides":[{"label":"top","axis":[0,0,1],"grip":"base","setup_minutes":2},
    {"label":"flip","axis":[0,0,-1],"grip":"shoulder","setup_minutes":3}],
    "features":[
    {"label":"pilot","kind":"pilot","axis":[0,0,1],"depth_mm":5,"center_mm":[0,0,1],"limits_mm":[3.9,4.1],"max_diameter_mm":4},
    {"label":"tap","kind":"tap","axis":[0,0,1],"needs":[0],"depth_mm":5,"center_mm":[0,0,0],"limits_mm":[4.9,5.1],"pilot_mm":[3.9,4.1]},
    {"label":"profile","kind":"contour","axis":[0,0,-1],"depth_mm":8,"max_diameter_mm":9,"corner_mm":3}],
    "tools":[{"label":"drill","family":"Drill","diameter_mm":4},
    {"label":"tap","family":"Tap","diameter_mm":5},
    {"label":"mill","family":"EndMill","diameter_mm":5,"flute_mm":10},
    {"label":"large","family":"EndMill","diameter_mm":8,"flute_mm":10}],
    "quotes":[{"feature":2,"side":1,"tool":2,"source":"made-up comparison","minutes":3}]
    }))
    .unwrap()
}
// All unspecified assembly evidence in these synthetic controls is explicit.
fn complete(mut j: Job) -> Job {
    for s in &mut j.sides {
        s.grip=Some(serde_json::from_value(json!({"source":"synthetic","faces":[1,2],"jaw_axis":0,"opening":30.,"pad_width":20.,"stock_height":20.,"parallel":38.1,"supported":[true,true]})).unwrap());
    }
    for f in &mut j.features {
        if f.through_clearance_mm.is_none() {
            f.blind = true;
        }
        if f.corner_mm.is_none() && f.kind != "pocket" {
            f.no_inside_corner = true;
        }
    }
    for t in &mut j.tools {
        t.available.get_or_insert(true);
        t.unit_mm = Some(0.001);
        t.flute_mm.get_or_insert(10.);
        t.stickout_mm.get_or_insert(12.);
        t.holder = Some(
            serde_json::from_value(json!({"source":"synthetic","sections":[[20.,25.,25.]]}))
                .unwrap(),
        );
    }
    for q in &mut j.quotes {
        q.clearance_mm.get_or_insert(2.);
    }
    for s in 0..j.sides.len() {
        for f in 0..j.features.len() {
            for t in 0..j.tools.len() {
                if !j
                    .quotes
                    .iter()
                    .any(|q| (q.side, q.feature, q.tool) == (s, f, t))
                {
                    j.quotes.push(crate::Quote {
                        side: s,
                        feature: f,
                        tool: t,
                        minutes: None,
                        clearance_mm: Some(2.),
                        source: "synthetic".into(),
                        load_pct: None,
                    });
                }
            }
        }
    }
    j
}
fn follow(g: &Graph, path: &[Pick]) -> State {
    path.iter()
        .fold(State::default(), |s, &p| g.pick(s, p).unwrap())
}
fn refused(job: Job, path: &[Pick], bad: Pick, key: &str) {
    let g = Graph::build(complete(job), policy()).unwrap();
    let s = follow(&g, path);
    assert_eq!(g.why_not(s, bad).unwrap()["rule"], key);
    assert!(g.pick(s, bad).is_err());
    assert!(
        !g.options(s)["options"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["pick"] == json!(bad))
    );
    assert_eq!(g.best(State::default())["status"], "open");
}
#[test]
fn tap_before_pilot() {
    refused(job(), &[Side(0)], Feature(1), "pilot")
}
#[test]
fn covered_by_jaws() {
    let mut j = job();
    j.sides.push(
        serde_json::from_value(json!({"label":"alternate","axis":[0,0,1],"grip":"rear"})).unwrap(),
    );
    // A second grip can finish the otherwise blocked piece.
    j.features[2].axis = [0., 0., 1.];
    j.sides[0].jaws = vec![2];
    refused(j, &[Side(0)], Feature(2), "jaws")
}
#[test]
fn stock_lost_before_flip() {
    let mut j = job();
    j.sides[1].loses_grip_after.push(0);
    // Ask on the observed prefix even though the look-ahead already rejects it.
    let g = Graph::build(complete(j), policy()).unwrap();
    let s = State::default();
    assert_eq!(g.why_not(s, Side(0)).unwrap()["rule"], "future");
    assert!(g.pick(s, Side(0)).is_err());
    assert!(g.pick(s, Side(1)).is_ok());
    let initial = g.options(s);
    assert_eq!(initial["count"], 1);
    assert_eq!(initial["options"][0]["pick"], json!(Side(1)));
    let past = s.advance(Side(0)).advance(Feature(0)).advance(Tool(0));
    assert_eq!(g.why_not(past, Side(1)).unwrap()["rule"], "grip");
    assert!(g.pick(past, Side(1)).is_err());
    assert!(
        !g.options(past)["options"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["pick"] == json!(Side(1)))
    );
}
#[test]
fn too_wide_for_corner() {
    refused(job(), &[Side(1), Feature(2)], Tool(3), "corner")
}
#[test]
fn tool_too_short() {
    let mut j = job();
    j.tools[3].diameter_mm = 5.;
    j.tools[3].stickout_mm = Some(7.);
    refused(j, &[Side(1), Feature(2)], Tool(3), "reach")
}
#[test]
fn unavailable_assembly() {
    let mut j = job();
    j.tools[3].diameter_mm = 5.;
    j.tools[3].available = Some(false);
    j.tools[3].buyable = Some(false);
    refused(j, &[Side(1), Feature(2)], Tool(3), "supply")
}
#[test]
fn wrong_side() {
    refused(job(), &[Side(0)], Feature(2), "axis")
}
#[test]
fn wrong_role() {
    let mut j = job();
    // Keep a full-size tap for the valid finish while testing a same-size impostor.
    j.tools.push(
        serde_json::from_value(json!({"label":"wrong role","family":"Tap","diameter_mm":4}))
            .unwrap(),
    );
    refused(j, &[Side(0), Feature(0)], Tool(4), "family")
}
#[test]
fn holder_touch() {
    let mut j = job();
    j.features[2].corner_mm = Some(5.);
    j.quotes[0].clearance_mm = Some(0.);
    refused(j, &[Side(1), Feature(2)], Tool(2), "collision")
}
#[test]
fn no_locating_face() {
    let mut j = job();
    j.sides[1].needs.push(0);
    refused(j, &[], Side(1), "seat")
}
#[test]
fn two_equivalent_tools_and_known_total() {
    let mut j = job();
    j.features.truncate(1);
    j.quotes.clear();
    j.tools.truncate(1);
    j.tools.push(
        serde_json::from_value(json!({"label":"spare","family":"Drill","diameter_mm":4})).unwrap(),
    );
    for t in 0..2 {
        j.quotes.push(
            serde_json::from_value(
                json!({"side":0,"feature":0,"tool":t,"source":"example","minutes":1}),
            )
            .unwrap(),
        );
    }
    let g = Graph::build(complete(j), policy()).unwrap();
    assert_eq!(
        g.options(follow(&g, &[Side(0), Feature(0)]))["class"],
        "equal time"
    );
    assert_eq!(g.best(State::default())["best_total_minutes"], 3.);
}
#[test]
fn budget_is_not_a_refusal() {
    let mut p = policy();
    p.max_states = 1;
    let g = Graph::build(complete(job()), p).unwrap();
    assert_eq!(g.options(State::default())["options"][0]["status"], "open");
    assert_eq!(g.best(State::default())["best_total_minutes"], "not known");
}
#[test]
fn order_and_replay_are_separate() {
    let mut j = job();
    j.trace = vec![Side(0), Feature(1)];
    let mut g = Graph::build(complete(j), policy()).unwrap();
    assert_eq!(g.replay().unwrap()["steps"][1]["miss"], "pilot");
    let s = follow(&g, &[Side(0), Feature(0), Tool(0)]);
    assert!(g.pick(s, Feature(1)).is_ok());
    assert!(g.pick(s, Feature(0)).is_err());
    assert_eq!(g.best(s)["best_total_minutes"], "not known");
}
#[test]
fn sim_branch_keeps_parent() {
    use camcraft_geometry::geometry::Point3;
    let parent =
        crate::verify::blank(Point3::new(0., 0., 0.), Point3::new(1., 1., 1.), 0.1, false).unwrap();
    use camcraft_sim::{
        cl::{Move, MoveKind},
        stock_sim::SimOp,
    };
    let moves = [Move::new(
        MoveKind::Feed,
        Point3::new(0., 0.5, 0.6),
        Point3::new(1., 0.5, 0.6),
        Some(300.),
    )];
    let cut = SimOp {
        moves: &moves,
        radius: 0.2,
        ball: false,
        cone: None,
        corner: None,
    };
    let child = crate::verify::cut(&parent, &[cut]).unwrap();
    assert!((child.top(0.5, 0.5) - 0.6).abs() < 1e-6);
    assert_eq!(parent.top(0.5, 0.5), 1.);
    assert_eq!(crate::verify::cut(&parent, &[]).unwrap().top(0.5, 0.5), 1.);
}
#[test]
fn a_size_limit_is_not_a_hint() {
    let mut j = job();
    j.tools.push(
        serde_json::from_value(json!({"label":"larger drill","family":"Drill","diameter_mm":4.01}))
            .unwrap(),
    );
    refused(j, &[Side(0), Feature(0)], Tool(4), "width");
}

#[test]
fn a_protected_floor_can_prevent_the_entire_plan() {
    let mut j = job();
    j.features[0].through_clearance_mm = Some(-0.01);
    let g = Graph::build(complete(j), policy()).unwrap();
    let s = State::default();
    assert_eq!(g.best(s)["status"], "dead end");
    assert_eq!(
        g.why_not(s.advance(Side(0)), Feature(0)).unwrap()["rule"],
        "stock"
    );
}

#[test]
fn missing_price_is_not_a_tie() {
    let mut j = job();
    j.features[2].corner_mm = None;
    let g = Graph::build(complete(j), policy()).unwrap();
    let s = follow(&g, &[Side(1), Feature(2)]);
    let list = g.options(s);
    assert_eq!(list["class"], "choice");
    assert_eq!(list["options"][0]["minutes_now"], 3.);
    assert_eq!(list["options"][1]["minutes_now"], "not known");
    assert_eq!(g.best(s)["best_total_minutes"], "not known");
}

#[test]
fn report_the_cheapest_when_costs_cover_every_finish() {
    let mut j = job();
    j.features.drain(..2);
    j.features[0].corner_mm = None;
    j.quotes[0].feature = 0;
    j.quotes.push(
        serde_json::from_value(
            json!({"side":1,"feature":0,"tool":3,"source":"made up","minutes":1}),
        )
        .unwrap(),
    );
    let g = Graph::build(complete(j), policy()).unwrap();
    let root = State::default();
    assert_eq!(g.best(root)["best_total_minutes"], 4.);
    let s = follow(&g, &[Side(1), Feature(0)]);
    assert_eq!(g.why_not(s, Tool(2)).unwrap()["behind_best_minutes"], 2.);
}
#[test]
fn earlier_flip_strands_the_thread_in_the_last_loading() {
    let g = Graph::build(complete(job()), policy()).unwrap();
    let s = follow(&g, &[Side(0), Feature(0), Tool(0)]);
    assert_eq!(g.why_not(s, Side(1)).unwrap()["rule"], "future");
    assert_eq!(g.options(s)["class"], "forced");
    let follow_on = g.pick(s, Feature(1)).unwrap();
    assert_eq!(g.options(follow_on)["options"][0]["opens"], json!(["flip"]));
}

#[test]
fn reject_incomplete_policy_and_missing_fact_links() {
    let mut p = policy();
    p.rules.remove("reach");
    assert!(Graph::build(complete(job()), p).is_err());
    let mut j = job();
    j.features[1].needs = vec![100];
    assert!(Graph::build(complete(j), policy()).is_err());
}

#[test]
fn policy_prices_each_change_once() {
    let mut j = job();
    j.features.truncate(2);
    j.quotes.clear();
    for i in 0..2 {
        j.quotes.push(
            serde_json::from_value(
                json!({"feature":i,"side":0,"tool":i,"minutes":1,"source":"example"}),
            )
            .unwrap(),
        );
    }
    let mut p = policy();
    p.change_minutes = Some(0.5);
    let g = Graph::build(complete(j), p).unwrap();
    assert_eq!(g.best(State::default())["best_total_minutes"], 4.5);
}
#[test]
fn rejects_foreign_side_index() {
    let g = Graph::build(complete(job()), policy()).unwrap();
    let s = follow(&g, &[Side(1)]);
    let mut j = job();
    j.sides.pop();
    j.quotes.clear();
    let other = Graph::build(complete(j), policy()).unwrap();
    assert!(other.options(s)["error"].is_string());
    assert!(other.pick(s, Feature(2)).is_err());
}
#[test]
fn future_explains_no_available_diameter() {
    let mut j = job();
    j.features[0].max_diameter_mm = Some(3.);
    let g = Graph::build(complete(j), policy()).unwrap();
    let reason = g.why_not(State::default(), Side(0)).unwrap();
    assert_eq!(reason["rule"], "future");
    let causes = &reason["features_without_a_fit"];
    assert_eq!(causes[0]["name"], "pilot");
    assert_eq!(causes[0]["unusable_assemblies"][0]["rule"], "width");
}
#[path = "review.rs"]
mod review;

#[path = "evidence_tests.rs"]
mod evidence_tests;

#[path = "planning_tests.rs"]
mod planning_tests;
