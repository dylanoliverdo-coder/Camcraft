//! #8203: the Face that `face_to_size` makes carries each stated number in
//! its own field. `FaceToSizeSpec::new` takes its numbers by position, so
//! each test states six different values and reads each one back from
//! `get_job`: two numbers that change places turn a test red (the plunge
//! feed in the cutting feed's place enters the stock at the cutting feed).
//!
//! Provenance: our own fixture over plain facing practice; no vendor
//! material consulted.
//!
//! Gate map: in the `mcp` suite, under face_to_size (crates/app/tests/mcp.rs).

use serde_json::{json, Value};

use super::{job, Client, CUTTER};

/// The Face's parameters, as `get_job` reports them.
fn face(c: &mut Client) -> Value {
    let ops = c.ops();
    assert_eq!(ops.len(), 1, "{ops:?}");
    ops[0]["params"]["face"].clone()
}

fn num(face: &Value, key: &str) -> f64 {
    face[key].as_f64().unwrap_or_else(|| panic!("the Face reports no number {key}: {face}"))
}

#[test]
fn face_to_size_writes_each_stated_number_into_its_own_field_of_the_face() {
    let mut c = Client::new();
    c.ok("add_tool", json!({ "catalog": CUTTER }));
    // Six different values: top Z, final Z, depth per pass, stepover, feed
    // and plunge feed. A swap of any two is seen in one field below.
    let mut stated = job();
    stated["top_z"] = json!(0.0);
    stated["final_z"] = json!(-1.5);
    stated["stepdown"] = json!(0.5);
    stated["stepover"] = json!(6.0);
    stated["feed"] = json!(900.0);
    stated["plunge_feed"] = json!(250.0);
    c.ok("face_to_size", stated);

    let f = face(&mut c);
    assert_eq!(num(&f, "feed"), 900.0, "the cutting feed: {f}");
    assert_eq!(num(&f, "plunge_feed"), 250.0, "the plunge feed: {f}");
    assert_eq!(num(&f, "stepdown"), 0.5, "the depth per pass: {f}");
    assert_eq!(num(&f, "stepover"), 6.0, "the stepover: {f}");
    assert_eq!(f["top_z"], json!({ "reference": "fixed", "offset": 0.0 }), "the top Z: {f}");
    assert_eq!(f["cut_z"], json!({ "reference": "fixed", "offset": -1.5 }), "the final Z: {f}");
}

/// A 10 mm mill with four teeth, S4000 F400, with F150 in a mild steel row.
fn mill(c: &mut Client) {
    c.ok("add_tool", json!({ "catalog": CUTTER }));
    let rows = json!([{ "material": "unknown", "rpm": 4000.0, "feed": 400.0 }, { "material": "mild_steel", "rpm": 2000.0, "feed": 150.0 }]);
    c.ok("edit_tool", json!({ "name": CUTTER, "patch": { "rpm": 4000.0, "feed": 400.0, "cutting_data": rows } }));
}

/// The S and F words of the program of one face to size that gives `feeds`.
fn posted(c: &mut Client, tag: &str, feeds: &Value) -> Vec<String> {
    let mut stated = job();
    let o = stated.as_object_mut().expect("the job is an object");
    o.remove("feed");
    o.remove("plunge_feed");
    o.extend(feeds.as_object().expect("feeds").clone());
    c.ok("face_to_size", stated);
    c.ok("generate", json!({}));
    let dir = super::tmp_dir(tag);
    let out = dir.join("face.nc");
    c.ok("post", json!({ "output": out.display().to_string(), "post": "Fanuc" }));
    let nc = std::fs::read_to_string(&out).expect("posted file");
    let _ = std::fs::remove_dir_all(&dir);
    let mut words: Vec<String> = Vec::new();
    for w in nc.split_whitespace() {
        let word = w.strip_prefix(['S', 'F']).is_some_and(|n| n.trim_end_matches('.').parse::<f64>().is_ok());
        if word && !words.iter().any(|x| x == w) {
            words.push(w.to_owned());
        }
    }
    words
}

#[test]
fn face_to_size_without_feeds_posts_those_of_its_tool_for_the_material_of_the_stock() {
    let cases: [(&str, Value, bool, &[&str]); 8] = [
        ("none", json!({}), false, &["S4000", "F100.", "F400."]),
        ("steel", json!({}), true, &["S2000", "F37.", "F150."]),
        ("both", json!({ "feed": 900.0, "plunge_feed": 250.0 }), false, &["S4000", "F250.", "F900."]),
        ("plunge", json!({ "plunge_feed": 60.0 }), false, &["S4000", "F60.", "F400."]),
        // The plunge feed is a quarter of the lower one: that of the tool, or the one given.
        ("high", json!({ "feed": 900.0 }), false, &["S4000", "F100.", "F900."]),
        ("low", json!({ "feed": 40.0 }), false, &["S4000", "F10.", "F40."]),
        // Never under 1 mm/min, which Fanuc writes as F0, and never above the feed that is given.
        ("least", json!({ "feed": 1.0 }), false, &["S4000", "F1."]),
        ("two", json!({ "feed": 2.0 }), false, &["S4000", "F1.", "F2."]),
    ];
    for (tag, feeds, steel, want) in cases {
        let mut c = Client::new();
        mill(&mut c);
        if steel {
            // The material of the block that stands, which the new box keeps.
            c.ok("set_stock", json!({ "box": { "dx": 50.0, "dy": 50.0, "dz": 10.0 } }));
            c.ok("set_stock_material", json!({ "material": "mild_steel" }));
        }
        assert_eq!(posted(&mut c, tag, &feeds), want, "{tag}");
    }
}

/// The catalog mill states F3000. A face to size had F1200 and F300 before, and has them still.
#[test]
fn a_faster_tool_does_not_raise_the_feeds_that_nobody_gave() {
    let mut c = Client::new();
    c.ok("add_tool", json!({ "catalog": CUTTER }));
    assert_eq!(posted(&mut c, "fast", &json!({})), ["S5800", "F300.", "F1200."]);
    let mut c = Client::new();
    c.ok("add_tool", json!({ "catalog": CUTTER }));
    assert_eq!(posted(&mut c, "fast-given", &json!({ "feed": 2500.0 })), ["S5800", "F300.", "F2500."]);
}

#[test]
fn a_plunge_feed_that_nobody_gave_is_never_above_a_given_feed_under_1() {
    let mut c = Client::new();
    mill(&mut c);
    let mut stated = job();
    stated["feed"] = json!(0.5);
    stated.as_object_mut().expect("the job is an object").remove("plunge_feed");
    c.ok("face_to_size", stated);
    let f = face(&mut c);
    assert_eq!((num(&f, "feed"), num(&f, "plunge_feed")), (0.5, 0.5));
}

#[test]
fn a_feed_of_zero_or_below_is_refused_when_it_stands_alone() {
    for key in ["feed", "plunge_feed"] {
        let mut c = Client::new();
        mill(&mut c);
        let mut stated = job();
        let o = stated.as_object_mut().expect("the job is an object");
        o.remove("feed");
        o.remove("plunge_feed");
        o.insert(key.into(), json!(0.0));
        let why = c.refused("face_to_size", stated);
        assert!(why.contains("must be more than 0, not 0"), "{key}: {why}");
        assert!(c.ops().is_empty() && !c.has_stock(), "nothing is made");
    }
}
