//! #5371: a 2D Chamfer honors "Do not touch". Its cone rides the picked
//! edge, so the ride is judged as a Trace or a Slot is: the whole tool
//! (cone, flutes, shank, holder) stays clear of every protected item by
//! the clearance on every cut, plunge and link, or the chamfer is refused
//! naming the item and the post is blocked. The cone is read as a cone,
//! not as the cylinder around it. A 2D Chamfer with no protected item
//! keeps its toolpath bit for bit.
//! Provenance: original synthetic plate, guard and tool dimensions; our
//! own hand arithmetic below; no vendor material consulted.

use crate::do_not_touch_support::{Client, tmp_dir, write_box_stl};
use camcraft_app::cl::Toolpath;
use camcraft_app::{model, operation, posting, project, world::new_world};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

#[path = "chamfer_sources.rs"]
mod sources;

#[path = "chamfer_frames.rs"]
mod frames;

/// The plate: x -30..30, y -20..20, z 0..10. The chamfer rides its top
/// outline; the guard stands beside the wall y = -20.
pub(super) const WALL_Y: f64 = -20.0;
/// The cone: D6, 90 degrees, 10 mm of flute, then an 8 mm shank of 4 mm
/// and a 28 mm holder of 20 mm. With a 1 mm chamfer the tip rides at Z9:
/// cone Z9..12, flutes to Z19, shank to Z23, holder to Z43. Each band is
/// (radius, bottom, top) above the tip: flutes, shank, holder.
const BANDS: [(f64, f64, f64); 3] = [(3.0, 3.0, 10.0), (4.0, 10.0, 14.0), (14.0, 14.0, 34.0)];
/// The cone is as wide as it is high (90 degrees), up to the flutes.
const CONE_TOP: f64 = 3.0;

/// The plate, a `guard` box 12 mm square and `height` tall whose side
/// stands `gap` mm outside the wall y = -20, the cone tool, and the
/// guard's top face and its top edge nearest the plate as picks.
pub(super) fn setup(tag: &str, height: f64, gap: f64) -> (PathBuf, Client, Value) {
    let dir = tmp_dir(tag);
    let (plate, guard) = (dir.join("plate.stl"), dir.join("guard.stl"));
    write_box_stl(&plate, -30.0, -20.0, 0.0, 30.0, 20.0, 10.0);
    write_box_stl(&guard, -6.0, -12.0, 0.0, 6.0, 0.0, height);
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": plate.display().to_string(), "name": "plate" }));
    c.ok("import_model", json!({ "path": guard.display().to_string(), "name": "guard" }));
    c.ok("set_stock", json!({ "from_model": "plate" }));
    c.ok("add_tool", json!({ "catalog": "CM-0600-90", "name": "Cone" }));
    c.ok("edit_tool", json!({ "name": "Cone", "patch": {
        "flute_len": 10.0, "shank_d": 8.0, "shank_len": 4.0, "holder_d": 28.0, "holder_len": 20.0
    } }));
    let feats = c.ok("list_features", json!({ "model": "guard", "kinds": ["faces", "chains"] }));
    let at = |f: &Value, axis: usize, v: f64| ["min", "max"].iter().all(|k| f["bounds"][k][axis].as_f64().is_some_and(|x| (x - v).abs() < 1e-6));
    let id = |list: &str, pick: &dyn Fn(&Value) -> bool| {
        feats[list].as_array().and_then(|a| a.iter().find(|f| pick(f))).and_then(|f| f["id"].as_str()).expect("guard feature").to_owned()
    };
    let face = id("faces", &|f| at(f, 2, height));
    let edge = id("chains", &|f| at(f, 2, height) && at(f, 1, 0.0));
    move_guard(&mut c, gap);
    (dir, c, json!([{ "model": "guard", "id": face }, { "model": "guard", "id": edge }]))
}

/// Stand the guard's near side `gap` mm outside the wall y = -20.
pub(super) fn move_guard(c: &mut Client, gap: f64) {
    c.ok("move_model", json!({ "name": "guard", "position": [0.0, WALL_Y - gap, 0.0] }));
}

/// A 1 mm x 45 degree chamfer of the plate's top outline (Z10).
pub(super) fn chamfer_params() -> Value {
    json!({
        "width": 1.0,
        "top_z": { "reference": "fixed", "offset": 10.0 },
        "clearance_z": { "reference": "fixed", "offset": 50.0 },
        "retract_z": { "reference": "fixed", "offset": 45.0 }
    })
}

fn add_chamfer(c: &mut Client) -> String {
    let added = c.ok("add_operation", json!({ "kind": "2D Chamfer", "tool": "Cone", "source": "plate", "params": chamfer_params() }));
    added["operation"].as_str().expect("2D Chamfer name").to_owned()
}

pub(super) fn protect(c: &mut Client, name: &str, clearance: f64, picks: &Value) {
    c.ok("set_operation_do_not_touch", json!({ "operation": name, "clearance": clearance, "picks": picks }));
}

pub(super) fn saved_path(c: &mut Client, dir: &Path, name: &str) -> Toolpath {
    let file = dir.join("chamfer.camproj");
    c.ok("save_project", json!({ "path": file }));
    let w = new_world();
    project::load(&w, &file).expect("reload the 2D Chamfer with its cache");
    let entity = model::find_by_name(&w, name).expect("saved operation");
    model::toolpath_of(&w, &entity).expect("cached 2D Chamfer").path
}

/// By hand: the least 3D distance from the whole tool to a guard `height`
/// tall with its side `gap` mm outside the wall, over every move sampled
/// each 0.1 mm. Each band is a cylinder above the tip; the cone is read
/// as discs of radius h at height h above the tip, each 0.01 mm.
pub(super) fn least_gap(path: &Toolpath, height: f64, gap: f64) -> f64 {
    let (y1, y0) = (WALL_Y - gap, WALL_Y - gap - 12.0);
    let mut least = f64::INFINITY;
    for m in &path.moves {
        let d = m.to - m.from;
        let n = (d.dot(d).sqrt() / 0.1).ceil().max(1.0) as usize;
        for k in 0..=n {
            let t = k as f64 / n as f64;
            let (x, y, z) = (m.from.x + d.x * t, m.from.y + d.y * t, m.from.z + d.z * t);
            let xy = (x.abs() - 6.0).max(0.0).hypot((y0 - y).max(y - y1).max(0.0));
            let band = |r: f64, lo: f64, hi: f64| (xy - r).max(0.0).hypot((z + lo - height).max(-(z + hi)).max(0.0));
            for (r, lo, hi) in BANDS {
                least = least.min(band(r, lo, hi));
            }
            for i in 0..=300 {
                let h = CONE_TOP * f64::from(i) / 300.0;
                least = least.min(band(h, h, h));
            }
        }
    }
    least
}

pub(super) fn no_avoid_hit(c: &mut Client, name: &str) {
    let ver = c.ok("verify", json!({ "name": name }));
    let hit = ver["findings"].as_array().is_some_and(|fs| fs.iter().any(|f| f["kind"] == json!("avoid_hit")));
    assert!(!hit, "a clear 2D Chamfer has no avoid_hit: {ver}");
}

#[test]
fn chamfer_beside_a_protected_tower_keeps_the_whole_tool_clear() {
    // A 24 mm tower 16 mm outside the wall: the 14 mm holder, whose base
    // rides at Z23, passes its top edge 2 mm away - past the 1 mm clearance.
    let (dir, mut c, picks) = setup("chamfer-clear", 24.0, 16.0);
    let name = add_chamfer(&mut c);
    let gen_plain = c.ok("generate", json!({ "name": name }));
    assert_eq!(gen_plain["generated"][0]["status"], json!("ok"), "{gen_plain}");
    let original = saved_path(&mut c, &dir, &name);
    assert!(!original.moves.is_empty());
    protect(&mut c, &name, 1.0, &picks);
    let got = c.ok("get_operation_do_not_touch", json!({ "operation": name }));
    assert_eq!(got["picks"].as_array().map(Vec::len), Some(2), "{got}");
    let gen_protected = c.ok("generate", json!({ "name": name }));
    assert_eq!(gen_protected["generated"][0]["status"], json!("ok"), "{gen_protected}");
    let clear = saved_path(&mut c, &dir, &name);
    assert_eq!(clear.moves, original.moves, "a clear 2D Chamfer keeps its ride");
    let least = least_gap(&clear, 24.0, 16.0);
    assert!((least - 2.0).abs() < 1e-6, "by hand the holder passes 2 mm from the tower: {least}");
    no_avoid_hit(&mut c, &name);
    let nc = dir.join("clear.nc");
    c.ok("post", json!({ "output": nc, "post": "Fanuc" }));
    assert!(nc.exists(), "a clear 2D Chamfer posts");
    std::fs::remove_dir_all(dir).expect("remove test files");
}

#[test]
fn chamfer_that_cannot_keep_clear_is_refused_naming_the_item_and_the_post_is_blocked() {
    // 14.5 mm outside the wall the holder passes the tower's top edge at
    // 0.5 mm: 0.5 mm short of the 1 mm clearance, and nothing is cut.
    let (dir, mut c, picks) = setup("chamfer-refused", 24.0, 14.5);
    let name = add_chamfer(&mut c);
    c.ok("generate", json!({ "name": name }));
    let plain = saved_path(&mut c, &dir, &name);
    assert!((least_gap(&plain, 24.0, 14.5) - 0.5).abs() < 1e-6, "by hand the holder passes at 0.5 mm");
    protect(&mut c, &name, 1.0, &picks);
    let problem = c.refused("generate", json!({ "name": name }));
    assert!(problem.contains("violates 'Do not touch' guard face"), "{problem}");
    assert!(problem.contains("2D Chamfer"), "the refusal names the operation kind: {problem}");
    assert!(problem.contains("(Holder, 0.500 mm short of 1.00 mm clearance)"), "{problem}");
    let file = dir.join("unsafe.nc");
    c.refused("post", json!({ "output": file, "post": "Fanuc" }));
    assert!(!file.exists(), "a refused 2D Chamfer must never post");
    // The same job with half the clearance has room and is cut.
    protect(&mut c, &name, 0.4, &picks);
    c.ok("generate", json!({ "name": name }));
    assert_eq!(saved_path(&mut c, &dir, &name).moves, plain.moves);
    std::fs::remove_dir_all(dir).expect("remove test files");
}

#[test]
fn the_cone_is_read_as_a_cone_and_not_as_the_cylinder_around_it() {
    // A step 11 mm tall, 1 mm over the plate top. At Z11 the cone is 2 mm
    // wide (tip at Z9), so a step 2.5 mm outside the wall is
    // 0.5 / sqrt(2) = 0.354 mm from the cone's flank: clear of 0.2 mm.
    // The 3 mm cylinder around the cone would stand 0.5 mm inside it.
    let (dir, mut c, picks) = setup("chamfer-cone", 11.0, 2.5);
    let name = add_chamfer(&mut c);
    c.ok("generate", json!({ "name": name }));
    let plain = saved_path(&mut c, &dir, &name);
    let by_hand = least_gap(&plain, 11.0, 2.5);
    assert!((by_hand - 0.5 / 2.0_f64.sqrt()).abs() < 0.01, "by hand: {by_hand}");
    protect(&mut c, &name, 0.2, &picks);
    let generated = c.ok("generate", json!({ "name": name }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    assert_eq!(saved_path(&mut c, &dir, &name).moves, plain.moves);
    no_avoid_hit(&mut c, &name);
    // The cone grown by the 0.2 mm clearance is 2 + 0.2 * sqrt(2) = 2.283 mm
    // wide at Z11. A step 2.2 mm outside the wall stands 0.083 mm inside
    // it, on the cone itself.
    move_guard(&mut c, 2.2);
    let problem = c.refused("generate", json!({ "name": name }));
    assert!(problem.contains("violates 'Do not touch' guard face"), "{problem}");
    assert!(problem.contains("(Flute, 0.083 mm short of 0.20 mm clearance)"), "{problem}");
    // 2.3 mm outside it the step is clear again, by 0.017 mm.
    move_guard(&mut c, 2.3);
    c.ok("generate", json!({ "name": name }));
    std::fs::remove_dir_all(dir).expect("remove test files");
}

#[test]
fn a_protected_face_of_the_chamfered_edge_is_refused_by_name() {
    let (dir, mut c, _) = setup("chamfer-own-face", 24.0, 30.0);
    let name = add_chamfer(&mut c);
    let feats = c.ok("list_features", json!({ "model": "plate", "kinds": ["faces"] }));
    let top = feats["faces"].as_array().expect("plate faces").iter()
        .find(|f| f["bounds"]["min"][2].as_f64().is_some_and(|z| (z - 10.0).abs() < 1e-6))
        .and_then(|f| f["id"].as_str()).expect("plate top face").to_owned();
    protect(&mut c, &name, 0.0, &json!([{ "model": "plate", "id": top }]));
    let problem = c.refused("generate", json!({ "name": name }));
    assert!(problem.contains("2D Chamfer: violates 'Do not touch' plate face"), "{problem}");
    assert!(problem.contains("(Flute, "), "the cone cuts the face it chamfers: {problem}");
    std::fs::remove_dir_all(dir).expect("remove test files");
}

#[test]
fn live_post_check_catches_a_hand_edited_chamfer_hit() {
    let (dir, mut c, picks) = setup("chamfer-live", 24.0, 16.0);
    let name = add_chamfer(&mut c);
    protect(&mut c, &name, 1.0, &picks);
    c.ok("generate", json!({ "name": name }));
    let file = dir.join("chamfer.camproj");
    c.ok("save_project", json!({ "path": file }));
    let w = new_world();
    project::load(&w, &file).expect("reload the protected 2D Chamfer");
    assert!(operation::avoid::live_avoid_problems(&w).is_empty(), "the clean 2D Chamfer passes the live check");
    // Hand edit: the cached ride moved 1.5 mm toward the tower.
    let e = model::find_by_name(&w, &name).expect("2D Chamfer entity");
    let mut cache = model::toolpath_of(&w, &e).expect("cached 2D Chamfer");
    for m in &mut cache.path.moves {
        m.from.y -= 1.5;
        m.to.y -= 1.5;
    }
    e.entity_view(&w).set(cache);
    let live = operation::avoid::live_avoid_problems(&w);
    assert!(live.iter().any(|why| why.contains(&name) && why.contains("guard face")), "{live:?}");
    let nc = dir.join("hand-edited.nc");
    let err = posting::post_setup(&w, &nc).expect_err("the hand-edited hit must block the post");
    assert!(err.contains("Do not touch"), "{err}");
    assert!(!nc.exists(), "a blocked post writes nothing");
    std::fs::remove_dir_all(dir).expect("remove test files");
}
