//! #3047: the Waterjet Profile takes its cut data from the nozzle's
//! recipe - the kerf, the cut feed and the dwell times of the row for
//! the stock material and the sheet thickness - when the op says so; no
//! recipe for that pair is refused by name, never the nearest thickness.
//! The option keeps through the file DTO, absent when off.
//! Provenance: our own tests over our own fixtures.
//!
//! The Feeds tab's readout and the sheet job report read the same
//! recipe (#6520).
//!
//! Gate map (#3047, #6520): covers app::operation (waterjet_recipe, job,
//! stamp), app::project (waterjet_dto), app::sheet_report.

use flecs_ecs::prelude::World;
use serde_json::{json, Value};

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, ChangeTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock, SetWorkMaterial};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine;
use camcraft_app::model;
use camcraft_app::operation::{OpParams, OpStatus, SrcRef};
use camcraft_app::project::{params_from_json, params_to_json};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::WorkMaterial;
use camcraft_app::waterjet_tools::{waterjet_tool, PierceMethod, WaterjetCutData};
use camcraft_app::world::new_world;

const NOZZLE: &str = "Nozzle";

const WATERJET: &str = r#"{"general":{"model":"Waterjet test","kind":"waterjet"},"kinematics":{"default":{"parts":[{"name":"X","type":"linear","travel":{"min":-100,"max":360}},{"name":"Y","type":"linear","travel":{"min":-150,"max":150}},{"name":"Z","type":"linear","travel":{"min":-20,"max":60}},{"name":"nozzle","type":"head"}]}},"controller":{"synced_configuration":{"parts":{"X":{"coordinate":0,"max_normal_speed":1000},"Y":{"coordinate":1,"max_normal_speed":700},"Z":{"coordinate":2,"max_normal_speed":500}}}}}"#;

/// A 40 x 40 x 5 plate, centred on the origin.
fn plate() -> Mesh {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let (lo, hi) = (-20.0, 20.0);
    let b = [p(lo, lo, 0.0), p(hi, lo, 0.0), p(hi, hi, 0.0), p(lo, hi, 0.0)];
    let t = [p(lo, lo, 5.0), p(hi, lo, 5.0), p(hi, hi, 5.0), p(lo, hi, 5.0)];
    let mut f = vec![
        Triangle::new(t[0], t[1], t[2]),
        Triangle::new(t[0], t[2], t[3]),
        Triangle::new(b[0], b[2], b[1]),
        Triangle::new(b[0], b[3], b[2]),
    ];
    for i in 0..4 {
        let j = (i + 1) % 4;
        f.push(Triangle::new(b[i], b[j], t[j]));
        f.push(Triangle::new(b[i], t[j], t[i]));
    }
    Mesh::from_facets(f)
}

/// The nozzle's one recipe: mild steel, 5 mm - feed 180, kerf 1.2.
fn recipe() -> CuttingRow {
    CuttingRow {
        waterjet: Some(WaterjetCutData {
            thickness: 5.0,
            kerf: 1.2,
            pierce_time: 2.0,
            abrasive_delay: 0.5,
            re_pierce_time: 0.0,
            pierce_method: PierceMethod::Stationary,
        }),
        ..CuttingRow::plain(Some(WorkMaterial::MildSteel), 0.0, 180.0)
    }
}

/// A waterjet document: the waterjet mounted, the plate on box stock,
/// `material` stated, and a 0.8 mm nozzle holding [`recipe`].
fn doc(material: WorkMaterial) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let m = machine::parse_mch(WATERJET).expect("valid waterjet");
    h.execute(&world, LoadMachine::new(&world, "wj.mch".into(), Some(m)).expect("mounts"));
    h.execute(&world, ImportModel::from_mesh("plate", plate()));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 5.0 }, Location::default()).expect("stock"));
    h.execute(&world, SetWorkMaterial::new(&world, Some(material)).expect("material"));
    let mut tool = waterjet_tool(0.8);
    tool.cutting = vec![recipe()];
    h.execute(&world, AddTool::new(&world, NOZZLE, tool).expect("nozzle"));
    (world, h)
}

/// The op through the file's own JSON door: stated feed 250, stated
/// dwell 1.5 s, the sheet from `bottom` up to 5.
fn op_json(use_recipe: bool, bottom: f64) -> Value {
    json!({ "waterjet_profile": {
        "clearance_z": 25.0, "top_z": 5.0, "bottom_z": bottom,
        "lead": "straight", "lead_in": 3.0, "lead_out": 2.0, "open_side": "center",
        "feed": 250.0, "pierce_time": 1.5, "abrasive_delay": 0.5,
        "use_recipe": use_recipe
    }})
}

fn create(world: &World, h: &mut History, params: OpParams) {
    h.execute(world, CreateOperation::new(world, "Jet1", NOZZLE, SrcRef::Entity("plate".into()), params).expect("op"));
}

fn params(v: &Value) -> OpParams {
    params_from_json(v).expect("the waterjet params parse")
}

#[test]
fn a_waterjet_profile_takes_its_cut_data_from_the_nozzle_recipe() {
    let (world, mut h) = doc(WorkMaterial::MildSteel);
    create(&world, &mut h, params(&op_json(true, 0.0)));
    h.execute(&world, GenerateOperation::new(&world, "Jet1").expect("generates"));
    let e = model::find_by_name(&world, "Jet1").expect("op");
    let path = model::toolpath_of(&world, &e).expect("generated").path;
    let feeds: Vec<f64> = path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).filter_map(|m| m.feed).collect();
    assert!(!feeds.is_empty(), "the outline is cut");
    assert!(feeds.iter().all(|&f| f != 250.0), "no move at the stated feed: {feeds:?}");
    assert!(feeds.contains(&180.0), "the recipe's feed cuts: {feeds:?}");
    // The kerf is the recipe's 1.2, not the nozzle's 0.8: the offset
    // outline stands 0.6 off the 40 mm plate's edge.
    let xs: Vec<f64> = path.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.to.x > 0.0 && m.to.y.abs() < 20.0).map(|m| m.to.x).collect();
    assert!(xs.iter().any(|x| (x - 20.6).abs() < 1e-3), "the outline at the recipe's kerf offset: {xs:?}");
    assert!(xs.iter().all(|x| (x - 20.4).abs() > 1e-3), "never at the nozzle's 0.8 kerf offset: {xs:?}");
    // A recipe read from the world is an input of the cache: a changed
    // material marks the op stale.
    assert_eq!(camcraft_app::operation::status_of(&world, &e), OpStatus::Ok);
    h.execute(&world, SetWorkMaterial::new(&world, Some(WorkMaterial::Brass)).expect("brass"));
    assert_eq!(camcraft_app::operation::status_of(&world, &e), OpStatus::Stale, "the material moved under the recipe");
}

#[test]
fn an_edited_recipe_row_marks_the_waterjet_profile_stale() {
    // Each recipe number the op reads is an input of the cache: an edit
    // of the kerf, a dwell or the feed leaves no old path at Ok.
    let (world, mut h) = doc(WorkMaterial::MildSteel);
    create(&world, &mut h, params(&op_json(true, 0.0)));
    let e = model::find_by_name(&world, "Jet1").expect("op");
    type Edit = (&'static str, fn(&mut CuttingRow));
    let edits: [Edit; 4] = [
        ("kerf", |r| if let Some(w) = r.waterjet.as_mut() { w.kerf = 1.4 }),
        ("pierce time", |r| if let Some(w) = r.waterjet.as_mut() { w.pierce_time = 3.0 }),
        ("abrasive delay", |r| if let Some(w) = r.waterjet.as_mut() { w.abrasive_delay = 0.8 }),
        ("feed", |r| r.feed = 200.0),
    ];
    for (what, edit) in edits {
        h.execute(&world, GenerateOperation::new(&world, "Jet1").expect("generates"));
        assert_eq!(camcraft_app::operation::status_of(&world, &e), OpStatus::Ok, "{what}: fresh");
        let t = model::find_by_name(&world, NOZZLE).and_then(|n| model::tool_of(&world, &n)).expect("nozzle");
        let mut next = t.clone();
        next.cutting.iter_mut().filter(|r| r.waterjet.is_some()).for_each(edit);
        h.execute(&world, ChangeTool::new(&world, NOZZLE, next).expect("the edit is sane"));
        assert_eq!(camcraft_app::operation::status_of(&world, &e), OpStatus::Stale, "the recipe's {what} moved");
    }
}

#[test]
fn no_recipe_for_the_material_or_thickness_is_refused_by_name() {
    // A 4 mm sheet: the 5 mm recipe is not the nearest-thickness stand-in.
    let (world, mut h) = doc(WorkMaterial::MildSteel);
    create(&world, &mut h, params(&op_json(true, 1.0)));
    let err = format!("{:?}", GenerateOperation::new(&world, "Jet1").err().expect("no 4 mm recipe is refused"));
    assert!(err.contains("no recipe") && err.contains("'Nozzle'") && err.contains("4.000 mm"), "{err}");
    // Brass at 5 mm: no row names the material.
    let (world, mut h) = doc(WorkMaterial::Brass);
    create(&world, &mut h, params(&op_json(true, 0.0)));
    let err = format!("{:?}", GenerateOperation::new(&world, "Jet1").err().expect("no brass recipe is refused"));
    assert!(err.contains("no recipe") && err.contains("5.000 mm") && err.to_lowercase().contains("brass"), "{err}");
}

/// #6520: the reader the Feeds page shows answers the feed the toolpath
/// cuts at - the recipe's 180, not the stated 250 - and the refusal of
/// generation word for word; with the option off it shows nothing.
#[test]
fn the_shown_cut_data_is_the_recipe_the_toolpath_cuts_at() {
    use camcraft_app::operation::waterjet_recipe::in_use;
    let shown = |world: &World, bottom: f64, on: bool| {
        let e = model::find_by_name(world, "Jet1").expect("op");
        let op = model::operation_of(world, &e).expect("op data");
        let nozzle = model::find_by_name(world, NOZZLE).and_then(|n| model::tool_of(world, &n)).expect("nozzle");
        in_use(world, op.setup.as_deref(), &op.src, &params(&op_json(on, bottom)), NOZZLE, &nozzle)
    };
    let (world, mut h) = doc(WorkMaterial::MildSteel);
    create(&world, &mut h, params(&op_json(true, 0.0)));
    let r = shown(&world, 0.0, true).expect("the option is on").expect("the 5 mm recipe reads");
    assert_eq!((r.feed, r.kerf, r.pierce_time, r.abrasive_delay), (180.0, Some(1.2), 2.0, 0.5));
    h.execute(&world, GenerateOperation::new(&world, "Jet1").expect("generates"));
    let e = model::find_by_name(&world, "Jet1").expect("op");
    let path = model::toolpath_of(&world, &e).expect("generated").path;
    assert!(path.moves.iter().filter_map(|m| m.feed).any(|f| f == r.feed), "the shown feed is the cut feed");
    assert!(shown(&world, 0.0, false).is_none(), "off: the stated numbers cut, nothing else is shown");
    let why = shown(&world, 1.0, true).expect("on").expect_err("no 4 mm recipe");
    assert!(why.contains("no recipe") && why.contains("'Nozzle'") && why.contains("4.000 mm"), "{why}");
}

/// #6520: the sheet job report's pierce delay is the one the job waits at
/// each pierce - the recipe's 2.0 + 0.5 s, not the stated 1.5 + 0.5 s.
#[test]
fn the_sheet_report_counts_the_recipes_pierce_delay() {
    for (on, want) in [(true, 2.5), (false, 2.0)] {
        let (world, mut h) = doc(WorkMaterial::MildSteel);
        create(&world, &mut h, params(&op_json(on, 0.0)));
        h.execute(&world, GenerateOperation::new(&world, "Jet1").expect("generates"));
        let report = camcraft_app::sheet_report::for_setup(&world, None);
        let [row] = report.ops.as_slice() else { panic!("one row: {:?}", report.ops) };
        assert!(row.generated && row.pierces > 0, "{row:?}");
        assert!((row.pierce_s - want).abs() < 1e-12, "recipe {on}: {row:?}");
    }
}

#[test]
fn the_recipe_option_round_trips_and_is_absent_when_off() {
    let on = params_to_json(&params(&op_json(true, 0.0)));
    assert_eq!(on["waterjet_profile"]["use_recipe"], json!(true), "{on}");
    let off = params_to_json(&params(&op_json(false, 0.0)));
    assert!(off["waterjet_profile"].get("use_recipe").is_none(), "an off option writes no key: {off}");
}
