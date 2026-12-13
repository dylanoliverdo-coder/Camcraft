//! Provenance: concrete move menu contracts.

use super::*;
fn checks() -> Vec<OrderCheck> {
    serde_json::from_str::<crate::Policy>(include_str!("../rules.json"))
        .unwrap()
        .order_checks
}
fn grade(prior: Value, required: Value) -> Value {
    let q:Question=serde_json::from_value(json!({
        "features":[{"id":"H","size":"D6x8","diameter_mm":6,"kinds":["spot","drill","tap","ream","chamfer"]},
        {"id":"W","size":"30x40","kinds":["outline"]},{"id":"E","size":"outside","wall":"W","kinds":["deburr"]}],
        "prior":prior,"spot_required":required
    })).unwrap();
    q.audit(&checks())
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|g| g["choices"].as_array().unwrap())
        .map(|c| {
            (
                format!(
                    "{} {}",
                    c["pass"].as_str().unwrap(),
                    c["kind"].as_str().unwrap()
                ),
                c["violation"].clone(),
            )
        })
        .collect::<serde_json::Map<String, Value>>()
        .into()
}
#[test]
fn precedence() {
    let m = grade(json!([]), json!(["H"]));
    for k in [
        "finish outline",
        "finish deburr",
        "prepare drill",
        "finish tap",
        "finish ream",
        "finish chamfer",
    ] {
        assert!(m[k].is_string());
    }
    assert_eq!(grade(json!([]), json!([]))["prepare drill"], Value::Null);
}
#[test]
fn progression() {
    let a = json!([{"kind":"outline","pass":"rough","sites":["W"],"left_mm":1},{"kind":"spot","pass":"prepare","sites":["H"]}]);
    let m = grade(a.clone(), json!(["H"]));
    assert!(m.get("prepare spot").is_none() && m.get("rough outline").is_none());
    assert_eq!(m.get("prepare drill"), Some(&Value::Null));
    assert_eq!(m.get("finish outline"), Some(&Value::Null));
    let m = grade(
        json!([{"kind":"outline","pass":"finish","sites":["W"]},{"kind":"drill","pass":"prepare","sites":["H"],"drill_mm":5}]),
        json!([]),
    );
    assert!(m.get("finish outline").is_none());
    // A tool diameter by itself cannot close a station.
    assert_eq!(m.get("prepare drill"), Some(&Value::Null));
    for k in [
        "finish tap",
        "finish ream",
        "finish deburr",
        "finish chamfer",
    ] {
        assert_eq!(m.get(k), Some(&Value::Null));
    }
}
#[test]
fn group_without_using_label() {
    let mut q:Question=serde_json::from_value(json!({"features":[{"id":"a","size":"D3","kinds":["drill"]},{"id":"b","size":"D3","kinds":["drill"]}],"prior":[],"spot_required":[]})).unwrap();
    let a = q.audit(&checks()).unwrap();
    assert_eq!(a[0]["sites"], json!(["a", "b"]));
    q.spot_required.insert("b".into());
    let b = q.audit(&checks()).unwrap();
    assert_eq!(a[0]["sites"], b[0]["sites"]);
    assert!(b[0]["choices"][0]["violation"].is_string());
}

#[test]
fn no_recut_on_finished_face_or_tapped_station() {
    let q: Question = serde_json::from_value(json!({
        "features":[{"id":"top","size":"10x10","kinds":["face"]},
                    {"id":"a","size":"D4","kinds":["tap","drill","spot","ream"]}],
        "prior":[{"sites":["top"],"kind":"face","pass":"finish","left_mm":0},
                 {"sites":["a"],"kind":"drill","pass":"prepare","drill_mm":3},
                 {"sites":["a"],"kind":"tap","pass":"finish"}],
        "spot_required":[]
    }))
    .unwrap();
    assert_eq!(q.audit(&checks()).unwrap(), json!([]));
}
#[test]
fn pilot_only_at_its_station() {
    let q: Question = serde_json::from_value(json!({
        "features":[{"id":"a","size":"D4","kinds":["tap"]},
                    {"id":"b","size":"D4","kinds":["tap"]}],
        "prior":[{"sites":["a"],"kind":"drill","pass":"prepare","drill_mm":3}],
        "spot_required":[]
    }))
    .unwrap();
    let out = q.audit(&checks()).unwrap();
    assert_eq!(out[0]["sites"], json!(["b"]));
    assert_eq!(out[0]["choices"][0]["violation"], "pilot before final hole");
    assert_eq!(out[1]["choices"][0]["violation"], Value::Null);
    assert!(q.menu(&[]).is_err());
}

fn query(v: Value) -> Question {
    serde_json::from_value(v).unwrap()
}
#[test]
fn mandatory_at_one_station_does_not_block_another() {
    let q = query(json!({"features":[
      {"id":"a","size":"D5","kinds":["spot","drill"],"requires":["spot_if_used"]},
      {"id":"b","size":"D5","kinds":["spot","drill"]}],
      "prior":[],"spot_required":["b"]}));
    let m = q.menu(&checks()).unwrap();
    let choices = |name: &str| {
        m.as_array()
            .unwrap()
            .iter()
            .find(|r| r["sites"][0] == name)
            .unwrap()["choices"]
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!(choices("a"), 1);
    assert_eq!(choices("b"), 2);
    assert!(m[0]["choices"][0].get("violation").is_none());
}
#[test]
fn block_required_order_and_keep_exceptions_visible() {
    for (kind, needs) in [
        ("tap", "pilot"),
        ("ream", "pilot"),
        ("bore", "pilot"),
        ("chamfer", "hole"),
        ("deburr", "wall"),
        ("outline", "rough"),
    ] {
        let mut v = json!({"features":[{"id":"a","size":"5","kinds":[kind]}],"prior":[]});
        let soft = query(v.clone()).menu(&checks()).unwrap();
        let last = soft[0]["choices"].as_array().unwrap().last().unwrap();
        assert_eq!(last["notes"].as_array().unwrap().len(), 1);
        v["features"][0]["requires"] = json!([needs]);
        let q = query(v);
        let hard = q.menu(&checks()).unwrap();
        if kind == "outline" {
            assert_eq!(hard[0]["choices"].as_array().unwrap().len(), 1);
            assert_eq!(hard[0]["choices"][0]["pass"], "rough");
        } else {
            assert_eq!(hard, json!([]));
        }
        assert!(
            q.audit(&checks()).unwrap()[0]["choices"]
                .as_array()
                .unwrap()
                .last()
                .unwrap()["blocked"][0]
                .is_string()
        );
    }
}
#[test]
fn confirmed_through_removes_every_move_at_only_that_station() {
    let mut v = json!({"features":[
        {"id":"a","xy_mm":[0,0],"diameter_mm":4,"size":"D4","kinds":["drill","ream","tap","chamfer"]},
        {"id":"b","xy_mm":[6,0],"diameter_mm":4,"size":"D4","kinds":["drill"]}],
        "prior":[{"kind":"drill","sites":["a"],"pass":"prepare","drill_mm":4}],
        "stock":{"low":[-10,-5,0],"high":[10,5,10],"cell":0.1,"probes":[
           {"id":"a","xy":[0,0],"through_mm":4},{"id":"b","xy":[6,0],"through_mm":4}],
           "operations":[{"axis":[0,0,1],"radius":2.3,"ball":false,"segments":[[[0,0,11],[0,0,1]]]}]}});
    assert_eq!(
        query(v.clone())
            .menu(&checks())
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        2
    );
    v["stock"]["operations"][0]["segments"][0][1][2] = json!(-1);
    let m = query(v.clone()).menu(&checks()).unwrap();
    assert_eq!(m.as_array().unwrap().len(), 1);
    assert_eq!(m[0]["sites"], json!(["b"]));
    assert_eq!(m[0]["stock"]["b"]["center_z_mm"], 10.);
    v["features"][0]["xy_mm"] = json!([0, 1]);
    assert!(query(v).menu(&checks()).is_err());
}
