//! The mill, the block and the posted words of the chains of #9636, for the tests beside it.
//!
//! Provenance: our own fixture; no vendor material consulted.

use serde_json::{json, Value};

use super::{job, tmp_dir, Client, CUTTER};

/// S4000 F400, mild steel S2000 F150, stainless S1500 F80. No row for brass.
pub(super) fn mill(c: &mut Client, name: &str, mild: f64) {
    c.ok("add_tool", json!({ "catalog": CUTTER, "name": name }));
    c.ok("edit_tool", rows(name, mild));
}

pub(super) fn rows(name: &str, mild: f64) -> Value {
    json!({ "name": name, "patch": { "rpm": 4000.0, "feed": 400.0, "cutting_data": [
        { "material": "unknown", "rpm": 4000.0, "feed": 400.0 },
        { "material": "mild_steel", "rpm": 2000.0, "feed": mild },
        { "material": "stainless_304", "rpm": 1500.0, "feed": 80.0 },
    ] } })
}

/// A client with the mill and a block of mild steel.
pub(super) fn in_mild_steel() -> Client {
    let mut c = Client::new();
    mill(&mut c, CUTTER, 150.0);
    c.ok("set_stock", json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } }));
    to(&mut c, "mild_steel");
    c
}

pub(super) fn to(c: &mut Client, material: &str) {
    c.ok("set_stock_material", json!({ "material": material }));
}

/// A face to size on the block, with the feeds that `given` states.
pub(super) fn face(c: &mut Client, given: Value) {
    let mut stated = job();
    let o = stated.as_object_mut().expect("the job is an object");
    for key in ["feed", "plunge_feed", "stock"] {
        o.remove(key);
    }
    o.insert("top_z".into(), json!(20.0));
    o.insert("final_z".into(), json!(19.0));
    o.extend(given.as_object().expect("feeds").clone());
    c.ok("face_to_size", stated);
}

/// The S and F words of the program, each one time.
pub(super) fn posted(c: &mut Client, tag: &str) -> Vec<String> {
    c.ok("generate", json!({}));
    let dir = tmp_dir(tag);
    let out = dir.join("chain.nc");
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
