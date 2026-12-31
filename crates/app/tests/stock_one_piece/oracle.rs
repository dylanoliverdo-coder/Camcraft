//! Which posts must be held, worked out from the text of the project file and from a job of the same shape
//! that is simulated ([`super::metal`]), and not from the check.
//! Provenance: our own tests.

use std::collections::BTreeSet;

use serde_json::Value;

use super::doc::Doc;
use super::law::{self, Law, Row};
use super::metal::{self, Does, Shape};

/// The names of the setups, their rows, and their shape where a job of that shape can be made.
fn read(d: &Doc) -> (Vec<String>, Vec<Row>, Option<Vec<Shape>>) {
    let file: Value = serde_json::from_str(&d.text()).expect("json");
    let entities = file["entities"].as_array().expect("entities");
    let named = |name: &Value| entities.iter().find(|e| e["name"] == *name);
    let mut order: Vec<&Value> = entities.iter().filter(|e| e["setup"].is_object()).collect();
    order.sort_by_key(|e| e["setup"]["order"].as_u64().expect("an order"));
    let names: Vec<String> = order.iter().map(|e| e["name"].as_str().expect("a name").to_owned()).collect();
    let mut does = vec![Does::Nothing; names.len()];
    for e in entities.iter().filter(|e| e["operation"].is_object()) {
        // The Face, the laser and the others of these tests all cut; a probe and a center punch do not.
        let (op, params) = (&e["operation"], &e["operation"]["params"]);
        let is = if !params["probe"].is_null() || !params["center_punch"].is_null() { Does::Probes } else if op["suppressed"] == Value::Bool(true) { Does::Off } else { Does::Cuts };
        let of = op["setup"].as_str().map_or(Some(0), |s| names.iter().position(|n| n == s));
        if let Some(does) = of.and_then(|i| does.get_mut(i)).filter(|does| **does != Does::Cuts) {
            *does = is;
        }
    }
    let (mut rows, mut shapes) = (Vec::new(), Some(Vec::new()));
    for (i, e) in order.iter().enumerate() {
        let (setup, stock) = (&e["setup"], named(&e["setup"]["stock"]));
        let linked = i > 0 && setup["relative_to"] == order[i - 1]["name"];
        let turned = i > 0 && setup["part_alignment"] != order[i - 1]["setup"]["part_alignment"];
        let picked = setup["stock_source"].as_str().filter(|_| i > 0).map(|word| word == "own");
        let word = stock.map(|s| &s["stock_material"]).filter(|m| m.is_string()).unwrap_or(&file["material"]);
        rows.push(Row {
            says: word.as_str().map(str::to_owned),
            has_stock: stock.is_some(),
            cuts: does[i] == Does::Cuts,
            own_picked: picked == Some(true),
            on_the_page: i > 0 && picked.map_or(linked || turned, |own| !own),
        });
        // A link, a block beside the others, a setup without a block and a second machine have no shape here.
        let size = stock.map(|s| &s["stock"]["box"]);
        let plain = |b: &&Value| b["dy"].as_f64() == Some(60.0) && b["dx"].as_f64() == Some(60.0);
        let high = size.filter(plain).and_then(|b| b["dz"].as_f64()).filter(|dz| *dz == 20.0 || *dz == 30.0).map(|dz| dz == 30.0);
        let whole = setup["relative_to"].is_null() && setup["machine"].is_null() && stock.is_some_and(|s| s["translation"][0].as_f64().is_none_or(|x| x == 0.0));
        let copy = stock.is_some_and(|s| s["copied_stock"] == Value::Bool(true));
        shapes = shapes.zip(high.filter(|_| whole)).map(|(mut all, high): (Vec<Shape>, bool)| {
            all.push(Shape { does: does[i], picked, turned, high, copy });
            all
        });
    }
    (names, rows, shapes)
}

/// What must be: the pairs and the warnings. `None` where no job of the same shape can be measured.
pub fn law_of(d: &Doc) -> Option<Law> {
    let (_, rows, shapes) = read(d);
    law::law(&rows, &metal::bodies(&shapes?))
}

fn names_of(d: &Doc, (held, warned): Law) -> Named {
    let (names, ..) = read(d);
    (held.into_iter().map(|(a, b)| (names[a].clone(), names[b].clone())).collect(), warned.into_iter().map(|i| names[i].clone()).collect())
}

/// The pairs, and the setups of a warning.
type Named = (BTreeSet<(String, String)>, BTreeSet<String>);

/// [`law_of`] by the names of the setups.
pub fn law(d: &Doc) -> Option<Named> {
    law_of(d).map(|law| names_of(d, law))
}

/// The pairs that must be there, and those where no job of the same shape can be measured: `None`.
pub fn pairs(d: &Doc) -> Option<BTreeSet<(String, String)>> {
    law(d).map(|law| law.0)
}

/// The pairs that the pages alone name. Each one of them is held always.
pub fn of_the_pages(d: &Doc) -> BTreeSet<(String, String)> {
    let (_, rows, _) = read(d);
    names_of(d, law::of_the_pages(&rows)).0
}
