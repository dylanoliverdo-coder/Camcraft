//! #6543: the lead angle of an indexable mill at command creation. A
//! lead angle that the insert cannot give (zero, negative, NaN, infinite,
//! over 90, a round insert, a wide corner) is refused by name and changes
//! nothing; an angle that is given is stored on the document's body row,
//! and the tool's cutting envelope is the very cutter that row derives.
//!
//! Provenance: our own pins over plain cutting-edge geometry.

use camcraft_app::commands::{CreateIndexableMill, History, SetStock};
use camcraft_app::component_library::{LibraryComponent, builtins};
use camcraft_app::model;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_assembly::components;
use camcraft_tools::milling_cutter::derive;
use flecs_ecs::prelude::World;

fn by_id(id: &str) -> LibraryComponent {
    builtins().into_iter().find(|c| c.component.id() == id).unwrap_or_else(|| panic!("missing '{id}'"))
}

fn world() -> (World, History) {
    let w = camcraft_app::world::new_world();
    let mut h = History::default();
    let stock = StockShape::Box { dx: 120.0, dy: 120.0, dz: 20.0 };
    h.execute(&w, SetStock::new(&w, stock, Location::default()).expect("stock"));
    (w, h)
}

fn refusal(
    w: &World,
    body: &str,
    insert: &str,
    lead: f64,
) -> String {
    CreateIndexableMill::new_with_lead(w, "T", &by_id(body), Some(&by_id(insert)), 4, &[], Some(lead))
        .err()
        .map(|e| e.to_string())
        .unwrap_or_else(|| panic!("lead {lead} should be refused"))
}

const FACE: &str = "builtin:body:face-mill-50-se1204";
const SEHT: &str = "builtin:insert:SEHT120408";
const FEED: &str = "builtin:body:high-feed-32-wnmu0604";
const WNMU: &str = "builtin:insert:WNMU060408";
const ROUND: &str = "builtin:body:round-insert-32-rpmt1204";
const RPMT: &str = "builtin:insert:RPMT1204M0-AL";

#[test]
fn a_lead_angle_is_stored_and_the_envelope_is_the_cutter_the_row_derives() {
    let (w, mut h) = world();
    let body = by_id(FACE);
    let insert = by_id(SEHT);
    let mut diameters = Vec::new();
    for (name, lead) in [("FM45", 45.0), ("FM60", 60.0), ("FM75", 75.0), ("FM80", 80.0)] {
        let cmd = CreateIndexableMill::new_with_lead(&w, name, &body, Some(&insert), 4, &[], Some(lead)).expect(name);
        h.execute(&w, cmd);
        let tool = model::tool_of(&w, &model::find_by_name(&w, name).expect(name)).expect("tool");
        let facts = tool.indexable.as_ref().expect("indexable facts");
        assert_eq!(facts.lead_angle_deg, Some(lead), "{name}: the tool states the angle that was asked");
        // The stored body row carries the same angle, and the tool is exactly what it derives.
        let rows = components(&w);
        let row = rows
            .iter()
            .find(|r| r.milling.is_some_and(|m| m.kapr_deg == lead && m.seat_count == Some(4)))
            .unwrap_or_else(|| panic!("{name}: no stored body row with KAPR {lead}"));
        let spec = row.milling.expect("milling");
        let cutter = derive(&row.component, &spec, &insert.component).expect("derive");
        assert_eq!(tool.diameter.to_bits(), cutter.diameter.to_bits(), "{name}: tool diameter is the derived cutting diameter");
        assert_eq!(tool.flutes, Some(cutter.flutes), "{name}");
        assert_eq!(facts.lead_angle_deg, cutter.lead_angle_deg, "{name}");
        diameters.push(tool.diameter);
    }
    // The angle changes the envelope: a flatter lead reaches a wider diameter.
    assert!(diameters.windows(2).all(|w| w[0] > w[1]), "diameter falls as the lead angle rises: {diameters:?}");
    // The library body itself is untouched (45 degrees).
    assert_eq!(by_id(FACE).milling.map(|m| m.kapr_deg), Some(45.0));
}

#[test]
fn no_lead_angle_keeps_the_body_angle_and_its_row() {
    let (w, mut h) = world();
    let cmd = CreateIndexableMill::new(&w, "FM", &by_id(FACE), Some(&by_id(SEHT)), 5, &[]).expect("create");
    h.execute(&w, cmd);
    let tool = model::tool_of(&w, &model::find_by_name(&w, "FM").expect("tool")).expect("tool");
    assert_eq!(tool.indexable.expect("facts").lead_angle_deg, Some(45.0));
    assert!(components(&w).iter().all(|r| r.component.id() != "user:body:face-mill-50-se1204-5z-k45"));
}

#[test]
fn a_hostile_lead_angle_is_refused_by_name_and_changes_nothing() {
    let (w, _h) = world();
    let before = components(&w).len();
    for lead in [0.0, -0.0, -45.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 90.000001, 91.0, 180.0, 1e300] {
        let msg = refusal(&w, FACE, SEHT, lead);
        assert!(msg.contains("face mill"), "names the cutter: {msg}");
        if lead.is_finite() {
            assert!(msg.contains("over 0 and at most 90"), "{lead}: {msg}");
        } else {
            assert!(msg.contains("non-finite"), "{lead}: {msg}");
        }
    }
    assert_eq!(components(&w).len(), before, "a refusal writes nothing");
    assert!(model::find_by_name(&w, "T").is_none());
}

#[test]
fn a_round_insert_takes_no_lead_angle() {
    let (w, _h) = world();
    let msg = refusal(&w, ROUND, RPMT, 45.0);
    assert!(msg.contains("round insert has no lead angle"), "{msg}");
}

#[test]
fn the_cutting_corner_limits_the_lead_angle() {
    // SEHT is a square insert: 90 + 90 = 180 has no end edge clearance, 89.9 has.
    let (w, mut h) = world();
    let msg = refusal(&w, FACE, SEHT, 90.0);
    assert!(msg.contains("180 or more") && msg.contains("SEHT"), "names the limit and the insert: {msg}");
    // The shoulder insert APMT (cutting corner 85, obtuse corner 95): 90 and 80 are valid. (Near 90 but not
    // at 90, the existing nose radius law of `derive` refuses by name, e.g. 85.5: that is not this rule.)
    let shoulder = by_id("builtin:body:square-shoulder-25-apmt1135");
    let apmt = by_id("builtin:insert:APMT113508");
    for lead in [80.0, 90.0] {
        let cmd = CreateIndexableMill::new_with_lead(&w, "SH", &shoulder, Some(&apmt), 3, &[], Some(lead));
        h.execute(&w, cmd.unwrap_or_else(|e| panic!("{lead}: {e}")));
        let tool = model::tool_of(&w, &model::find_by_name(&w, "SH").expect("tool")).expect("tool");
        assert_eq!(tool.indexable.expect("facts").lead_angle_deg, Some(lead));
        assert!(h.undo(&w));
    }
    // The trigon WNMU (cutting corner 80) takes the high-feed angles and more.
    for lead in [15.0, 20.0, 20.5, 60.0] {
        let cmd = CreateIndexableMill::new_with_lead(&w, "HF", &by_id(FEED), Some(&by_id(WNMU)), 4, &[], Some(lead));
        h.execute(&w, cmd.unwrap_or_else(|e| panic!("{lead}: {e}")));
        let tool = model::tool_of(&w, &model::find_by_name(&w, "HF").expect("tool")).expect("tool");
        assert_eq!(tool.indexable.expect("facts").lead_angle_deg, Some(lead));
        assert!(h.undo(&w));
    }
}

#[test]
fn an_insert_larger_than_the_body_is_refused_and_a_refusal_writes_nothing() {
    let (w, _h) = world();
    let mut body = by_id(FACE);
    for dc in [1.0, 600.0] {
        if let Some(m) = body.milling.as_mut() {
            m.dc = dc;
        }
        let err = CreateIndexableMill::new_with_lead(&w, "T", &body, Some(&by_id(SEHT)), 4, &[], Some(60.0))
            .err()
            .unwrap_or_else(|| panic!("DC {dc} should be refused"));
        assert!(!err.to_string().is_empty());
    }
    assert!(model::find_by_name(&w, "T").is_none());
}
