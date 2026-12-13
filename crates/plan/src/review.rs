//! Regression controls for the process graph review. Synthetic dimensions only.
use super::*;

#[test]
fn missing_grip_is_a_conditional_pick() {
    let mut j = complete(job());
    j.sides[0].grip = None;
    let g = Graph::build(j, policy()).unwrap();
    assert!(g.pick(State::default(), Side(0)).unwrap().conditional);
    assert_eq!(
        g.why_not(State::default(), Side(0)).unwrap()["status"],
        "open"
    );
}
#[test]
fn nonfinite_tool_cannot_pass() {
    let mut j = complete(job());
    j.tools[2].diameter_mm = f64::NAN;
    assert!(Graph::build(j, policy()).is_err());
}
#[test]
fn missing_tool_facts_require_review_when_picked() {
    let mut j = complete(job());
    j.tools[2].flute_mm = None;
    let g = Graph::build(j, policy()).unwrap();
    let s = State::default().advance(Side(1)).advance(Feature(2));
    assert!(g.pick(s, Tool(2)).unwrap().conditional);
}
#[test]
fn rounded_direction_is_normalized() {
    let mut j = complete(job());
    j.sides[1].axis = [0., 0., -0.9999];
    assert!(Graph::build(j, policy()).is_ok());
}
fn one() -> Job {
    let mut j = job();
    j.features.drain(..2);
    j.quotes[0].feature = 0;
    complete(j)
}
fn pending() -> State {
    State::default().advance(Side(1)).advance(Feature(0))
}
#[test]
fn each_missing_input_is_excluded_from_legal_count() {
    for n in 0..8 {
        let mut j = one();
        match n {
            0 => j.features[0].depth_mm = None,
            1 => j.features[0].max_diameter_mm = None,
            2 => j.tools[2].flute_mm = None,
            3 => j.tools[2].stickout_mm = None,
            4 => j.tools[2].holder = None,
            5 => j.quotes[0].clearance_mm = None,
            6 => j.tools[2].available = None,
            _ => j.tools[2].holder = Some("Default Holder".into()),
        }
        let g = Graph::build(j, policy()).unwrap();
        let row = g.why_not(pending(), Tool(2)).unwrap();
        assert_eq!(row["status"], "open", "case {n}");
        assert!(!row["missing"].as_str().unwrap().is_empty());
        assert_eq!(g.options(pending())["confirmed"], 0);
        assert!(g.pick(pending(), Tool(2)).unwrap().conditional);
        assert_eq!(g.best(State::default())["exhaustive"], false);
    }
}
#[test]
fn tap_and_reamer_recheck_the_pilot() {
    for role in ["tap", "ream"] {
        for n in 0..4 {
            let mut j = complete(job());
            j.features[1].kind = role.into();
            match n {
                0 => j.features[0].center_mm = Some([1., 0., 0.]),
                1 => j.features[0].axis = [0., 0., -1.],
                2 => j.features[0].limits_mm = Some([3., 3.2]),
                _ => j.features[0].center_mm = None,
            }
            let g = Graph::build(j, policy()).unwrap();
            let s = State::default()
                .advance(Side(0))
                .advance(Feature(0))
                .advance(Tool(0));
            let row = g.why_not(s, Feature(1)).unwrap();
            if n == 3 {
                assert_eq!(row["status"], "open")
            } else {
                assert_eq!(row["rule"], "pilot")
            }
        }
    }
}
#[test]
fn slot_reach_is_neck_and_shoulder_not_disc() {
    for n in 0..4 {
        let mut j = one();
        let f = &mut j.features[0];
        f.kind = "slot".into();
        f.slot_height_mm = Some(2.);
        f.neck_space_mm = Some(4.);
        let t = &mut j.tools[2];
        t.family = "Keyseat".into();
        t.thickness_mm = Some(2.);
        t.flute_mm = Some(2.);
        t.neck_diameter_mm = Some(3.);
        t.neck_mm = Some(8.);
        t.shoulder_mm = Some(10.);
        match n {
            1 => t.neck_mm = Some(7.),
            2 => t.shoulder_mm = Some(7.),
            3 => t.thickness_mm = Some(3.),
            _ => (),
        }
        let g = Graph::build(j, policy()).unwrap();
        let row = g.why_not(pending(), Tool(2)).unwrap();
        if n == 0 {
            assert_eq!(row["status"], "confirmed")
        } else {
            assert_eq!(row["rule"], if n == 3 { "width" } else { "reach" })
        }
    }
}
#[test]
fn hole_limits_beat_general_which_beats_nominal() {
    for (d, band, want) in [
        (4.01, None, "confirmed"),
        (4.03, None, "forbidden"),
        (4.01, Some([3.99, 4.]), "forbidden"),
        (4.0004, Some([3.99, 4.]), "open"),
    ] {
        let mut j = job();
        j.features.truncate(1);
        j.quotes.clear();
        let f = &mut j.features[0];
        f.max_diameter_mm = None;
        f.nominal_mm = Some(4.);
        f.limits_mm = band;
        f.general_mm = Some(0.02);
        j.tools[0].diameter_mm = d;
        let g = Graph::build(complete(j), policy()).unwrap();
        assert_eq!(
            g.why_not(
                State::default().advance(Side(0)).advance(Feature(0)),
                Tool(0)
            )
            .unwrap()["status"],
            want
        );
    }
}
#[test]
fn independent_prior_repeat_empty_done_limit() {
    let mut j = complete(job());
    j.features[1].kind = "face".into();
    let g = Graph::build(j, policy()).unwrap();
    let top = State::default().advance(Side(0));
    let past = top.advance(Feature(0)).advance(Tool(0));
    for (s, p, rule) in [
        (top, Feature(1), "prior"),
        (top, Side(0), "repeat"),
        (past, Feature(0), "done"),
        (past.advance(Side(1)), Side(0), "limit"),
    ] {
        assert_eq!(g.why_not(s, p).unwrap()["rule"], rule);
    }
    assert_eq!(
        Graph::build(one(), policy())
            .unwrap()
            .why_not(State::default(), Side(0))
            .unwrap()["rule"],
        "empty"
    );
}
#[test]
fn width_reach_equality_and_either_supply() {
    for flag in [false, true] {
        let mut j = one();
        j.features[0].max_diameter_mm = Some(5.);
        let t = &mut j.tools[2];
        t.flute_mm = Some(8.);
        t.stickout_mm = Some(8.);
        t.available = Some(flag);
        t.buyable = Some(!flag);
        let g = Graph::build(j, policy()).unwrap();
        assert!(g.pick(pending(), Tool(2)).is_ok());
    }
}
#[test]
fn unpriced_parallel_finish_has_no_certified_best() {
    let mut j = one();
    j.features[0].corner_mm = None;
    j.features[0].no_inside_corner = true;
    let g = Graph::build(j, policy()).unwrap();
    let b = g.best(pending());
    assert_eq!(b["priced_witness_minutes"], 3.);
    assert_eq!(b["minimum_certified"], false);
    assert_eq!(b["best_total_minutes"], "not known");
}
#[test]
fn spindle_is_part_of_the_memo_key() {
    let mut j = complete(job());
    j.features[0].kind = "outline".into();
    j.features[0].max_diameter_mm = Some(10.);
    j.features[1].kind = "outline".into();
    j.features[1].max_diameter_mm = Some(10.);
    for q in &mut j.quotes {
        q.minutes = Some(1.);
    }
    let mut p = policy();
    p.change_minutes = Some(1.);
    let g = Graph::build(j, p).unwrap();
    let mut totals = vec![];
    for t in [2, 3] {
        let s = follow(
            &g,
            &[
                Side(0),
                Feature(0),
                Tool(t),
                Feature(1),
                Tool(t),
                Side(1),
                Feature(2),
            ],
        );
        totals.push(g.best(s)["best_total_minutes"].as_f64().unwrap());
    }
    assert_eq!(totals, [1., 2.]);
}
#[test]
fn no_grip_does_not_create_a_legal_prefix() {
    let mut j = one();
    j.sides[1].grip = None;
    j.trace = vec![Side(1), Feature(0), Tool(2)];
    let mut g = Graph::build(j, policy()).unwrap();
    let w = g.replay().unwrap();
    assert_eq!(w["steps"][0]["legal_prefix"], true);
    assert_eq!(w["steps"][2]["legal_prefix"], false);
}
#[test]
fn jaw_and_missing_axis_dead_ends_have_reasons() {
    for jaw in [true, false] {
        let mut j = complete(job());
        if jaw {
            j.sides[1].jaws.push(2)
        } else {
            j.features[2].axis = [1., 0., 0.]
        }
        let g = Graph::build(j, policy()).unwrap();
        let w = g.why_not(State::default(), Side(0)).unwrap();
        assert_eq!(w["rule"], "future");
        assert_eq!(
            w["features_without_a_fit"][0]["unusable_assemblies"][0]["rule"],
            if jaw { "jaws" } else { "axis" }
        );
    }
}
#[test]
fn spot_is_for_the_edge_not_the_outline() {
    for kind in ["outline", "step", "slot", "chamfer", "deburr"] {
        let mut j = one();
        j.features[0].kind = kind.into();
        j.tools[2].family = "Spot".into();
        let g = Graph::build(j, policy()).unwrap();
        let row = g.why_not(pending(), Tool(2)).unwrap();
        if matches!(kind, "chamfer" | "deburr") {
            assert_eq!(row["status"], "confirmed")
        } else {
            assert_eq!(row["rule"], "family")
        }
    }
}
#[test]
fn ranking_uses_role_counts_and_keeps_an_unknown_out_of_the_legal_total() {
    let mut j = one();
    j.features[0].corner_mm = Some(5.);
    j.tools[3].uses.insert("contour".into(), 9);
    let g = Graph::build(j, policy()).unwrap();
    assert_eq!(g.ranked(pending())[0], (Tool(3), true, 9));
    assert_eq!(g.options(pending())["options"][0]["pick"], json!(Tool(3)));
    let mut j = one();
    j.features[0].corner_mm = Some(5.);
    j.tools[3].holder = None;
    let g = Graph::build(j, policy()).unwrap();
    let row = g.options(pending());
    assert_eq!(row["confirmed"], 1);
    assert_eq!(row["open"], 1);
}
#[test]
fn no_print_oversize_keeps_the_note_and_stays_unknown() {
    let mut j = job();
    j.features.truncate(1);
    j.quotes.clear();
    j.features[0].max_diameter_mm = None;
    j.features[0].limits_mm = None;
    j.features[0].nominal_mm = Some(3.99);
    let g = Graph::build(complete(j), policy()).unwrap();
    let r = g
        .compare(&[crate::Observation {
            side: 0,
            pieces: vec![0],
            tool: Some(0),
            footprint: None,
        }])
        .unwrap();
    assert_eq!(r["steps"][2]["note"], "synthetic");
    assert_eq!(r["steps"][2]["open"], false);
    assert_eq!(r["steps"][2]["rank"], 1);
}
#[test]
fn a_missing_rule_and_nonfinite_prices_reject_the_job() {
    let mut j = one();
    j.quotes[0].minutes = Some(f64::INFINITY);
    assert!(Graph::build(j, policy()).is_err());
    let mut p = policy();
    p.rules.remove("unknown");
    assert!(Graph::build(one(), p).is_err());
}
#[test]
fn a_zero_time_budget_is_not_exhaustive() {
    let mut p = policy();
    p.max_ms = 0;
    let g = Graph::build(one(), p).unwrap();
    assert_eq!(g.stats()["exhaustive"], false);
    assert_eq!(g.options(State::default())["confirmed"], 0);
}
#[test]
fn machine_counts_do_not_make_a_bad_choice_legal() {
    let mut j = one();
    j.tools[3].uses.insert("contour".into(), 1000);
    let g = Graph::build(j, policy()).unwrap();
    let v = g.ranked(pending());
    assert_eq!(v, vec![(Tool(2), true, 0)]);
    assert_eq!(g.why_not(pending(), Tool(3)).unwrap()["rule"], "corner");
}
#[test]
fn axis_projection_preserves_a_displaced_axial_start() {
    let mut j = complete(job());
    j.features[0].center_mm = Some([0., 0., 10.]);
    let g = Graph::build(j, policy()).unwrap();
    assert!(
        g.pick(follow(&g, &[Side(0), Feature(0), Tool(0)]), Feature(1))
            .is_ok()
    );
}
#[test]
fn crossed_setup_and_wrong_group_are_rejected() {
    let g = Graph::build(complete(job()), policy()).unwrap();
    let s = State::default()
        .advance(Side(0))
        .advance(Feature(0))
        .advance(Tool(0))
        .advance(Side(1));
    assert_eq!(g.why_not(s, Feature(1)).unwrap()["rule"], "axis");
    assert!(
        g.compare(&[crate::Observation {
            side: 0,
            pieces: vec![123],
            tool: None,
            footprint: None,
        }])
        .is_err()
    );
}
