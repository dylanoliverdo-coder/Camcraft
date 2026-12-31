//! #9123: a V-Carve of the picked top face of a block with a letter
//! engraved in it cuts the face round the letter, not the letter. The
//! operation names that before the post. The picked ground round a raised
//! letter and the picked edges of the letter carve with no finding.
//!
//! Provenance: our own fixture (a block and the letter L, built in code);
//! no vendor material consulted.

use super::*;

use camcraft_app::operation::{FeatureSel, GeoSel};

/// The land of the block, mm.
const LAND: f64 = 10.0;
/// The words of the finding, and its tag in `verify`.
const WORDS: &str = "goes round a shape that is lower than the picked face";
const TAG: &str = "carves_round_recess";

fn pt(p: &Point2, z: f64) -> Point3 {
    Point3::new(p.x, p.y, z)
}

/// A 30 x 30 block with its land at [`LAND`] and the letter L in it at
/// `letter_z`: engraved under the land, raised over it.
fn block(letter_z: f64) -> Mesh {
    let rect = [(-15.0, -15.0), (15.0, -15.0), (15.0, 15.0), (-15.0, 15.0)].map(|(x, y)| Point2::new(x, y));
    let letter = LETTER.map(|(x, y)| Point2::new(x, y));
    let whole = Region::new(vec![Loop::new(rect.to_vec()).expect("loop")]).expect("region");
    let shape = Region::new(vec![Loop::new(letter.to_vec()).expect("loop")]).expect("region");
    let land = whole.difference(&shape).expect("land");
    let mut f = Vec::new();
    for (region, z) in [(&land, LAND), (&shape, letter_z)] {
        for t in region.triangles().expect("triangles") {
            f.push(Triangle::new(pt(&t[0], z), pt(&t[1], z), pt(&t[2], z)));
        }
    }
    for t in whole.triangles().expect("triangles") {
        f.push(Triangle::new(pt(&t[0], 0.0), pt(&t[2], 0.0), pt(&t[1], 0.0)));
    }
    // The sides of the block, then the wall of the letter. The wall of a
    // recess faces the inside of the letter: `low` over `high` turns it.
    for (ring, low, high) in [(&rect[..], 0.0, LAND), (&letter[..], LAND, letter_z)] {
        for i in 0..ring.len() {
            let (a, b) = (&ring[i], &ring[(i + 1) % ring.len()]);
            f.push(Triangle::new(pt(a, low), pt(b, low), pt(b, high)));
            f.push(Triangle::new(pt(a, low), pt(b, high), pt(a, high)));
        }
    }
    Mesh::from_facets(f)
}

/// The block on a stock of its own height, moved by `at`.
fn block_job(letter_z: f64, at: Point3) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == VBIT).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, VBIT, tool).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("part", block(letter_z)));
    let e = model::find_by_name(&world, "part").expect("part");
    let place = Location { pos: at, ..Location::default() };
    e.entity_view(&world).set(place);
    let dz = LAND.max(letter_z);
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 30.0, dy: 30.0, dz }, place).expect("stock"));
    (world, h)
}

/// The pick of the level face at `z` of the part's own frame.
fn face(world: &World, z: f64) -> SrcRef {
    let e = model::find_by_name(world, "part").expect("part");
    let features = model::features_of(world, &e).expect("features");
    let level = |f: &&camcraft_app::geometry::feature::Face| f.normal[2].abs() > 0.9 && (f.offset * f.normal[2] - z).abs() < 1e-6;
    let id = features.faces.iter().find(level).expect("the face").id;
    SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(id) }])
}

fn named(tp: &camcraft_app::schema::Toolpath) -> Vec<&Warning> {
    tp.warnings.iter().filter(|w| w.to_string().contains(WORDS)).collect()
}

/// Whether `x`, `y` is in the letter (its two strokes).
fn in_letter(x: f64, y: f64) -> bool {
    (-6.0..=6.0).contains(&x) && (-7.0..=-3.0).contains(&y) || (-6.0..=-2.0).contains(&x) && (-7.0..=7.0).contains(&y)
}

/// The ends of the cutting moves under `top`: how many are in the letter,
/// and how many are on the land.
fn cuts(tp: &camcraft_app::schema::Toolpath, top: f64, at: Point3) -> (usize, usize) {
    let low = || tp.path.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.to.z < top - 1e-6);
    let letter = low().filter(|m| in_letter(m.to.x - at.x, m.to.y - at.y)).count();
    (letter, low().count() - letter)
}

fn posted(world: &World, tag: &str) -> String {
    let out = nc(tag);
    let _ = std::fs::remove_file(&out);
    posting::post_setup(world, &out).unwrap_or_else(|e| panic!("{tag} posts: {e}"));
    let text = std::fs::read_to_string(&out).expect("the program");
    let _ = std::fs::remove_file(&out);
    text
}

#[test]
fn a_picked_top_face_with_an_engraved_letter_is_named_before_the_post() {
    let origin = Point3::new(0.0, 0.0, 0.0);
    let (world, mut h) = block_job(LAND - 0.2, origin);
    let tp = generated_from(&world, &mut h, face(&world, LAND), carve(LAND, 0.2, false));
    let (letter, land) = cuts(&tp, LAND, origin);
    assert!(letter == 0 && land > 0, "the path cuts the land and not the letter: {letter} / {land}");
    let found = named(&tp);
    assert_eq!(found.len(), 1, "one finding names it: {:?}", tp.warnings);
    assert!(tp.warnings.iter().all(|w| !w.blocks_post()), "it holds no post: {:?}", tp.warnings);
    // The note and the finding stay in the document: the program is as before.
    let text = posted(&world, "picked-face").to_lowercase();
    assert!(text.contains("g01") && !text.contains("picked face") && !text.contains("lower than"), "{text}");
}

#[test]
fn a_moved_block_is_read_where_it_stands() {
    let at = Point3::new(40.0, -25.0, 3.0);
    let (world, mut h) = block_job(LAND - 0.2, at);
    let tp = generated_from(&world, &mut h, face(&world, LAND), carve(LAND + at.z, 0.2, false));
    let (letter, land) = cuts(&tp, LAND + at.z, at);
    assert!(letter == 0 && land > 0, "the path cuts the land and not the letter: {letter} / {land}");
    assert_eq!(named(&tp).len(), 1, "one finding names it: {:?}", tp.warnings);
}

/// Top is the top of the letter and Bottom is the ground: the usual job.
#[test]
fn the_picked_ground_round_raised_letters_carves_with_no_finding() {
    let origin = Point3::new(0.0, 0.0, 0.0);
    let (world, mut h) = block_job(LAND + 1.0, origin);
    let tp = generated_from(&world, &mut h, face(&world, LAND), carve(LAND + 1.0, 1.0, true));
    let (letter, land) = cuts(&tp, LAND + 1.0, origin);
    assert!(letter == 0 && land > 0, "{letter} / {land}");
    assert!(tp.warnings.is_empty(), "{:?}", tp.warnings);
}

/// Top is the picked ground itself, and the letter stands over it: here
/// the material over Top alone tells the letter from an engraved one.
#[test]
fn a_ground_at_top_with_the_letter_over_it_carves_with_no_finding() {
    let origin = Point3::new(0.0, 0.0, 0.0);
    let (world, mut h) = block_job(LAND + 0.5, origin);
    let tp = generated_from(&world, &mut h, face(&world, LAND), carve(LAND, 1.0, true));
    let (letter, land) = cuts(&tp, LAND, origin);
    assert!(letter == 0 && land > 0, "{letter} / {land}");
    assert!(tp.warnings.is_empty(), "{:?}", tp.warnings);
}

#[test]
fn the_picked_edges_of_the_engraved_letter_carve_with_no_finding() {
    let origin = Point3::new(0.0, 0.0, 0.0);
    let (world, mut h) = block_job(LAND - 0.2, origin);
    // Each edge of the letter at the land is a chain of its own.
    let e = model::find_by_name(&world, "part").expect("part");
    let features = model::features_of(&world, &e).expect("features");
    let rim = |p: [f64; 3]| p[2] == LAND && p[0].abs() < 7.0 && p[1].abs() < 8.0;
    let of_letter = |c: &camcraft_app::geometry::feature::Chain| {
        c.edges.iter().map(|&i| &features.edges[i as usize]).all(|t| [t.a, t.b].iter().all(|&v| rim(features.verts[v as usize])))
    };
    let picks: Vec<GeoSel> = camcraft_app::geometry::feature::chains(&features)
        .iter()
        .filter(|c| of_letter(c))
        .map(|c| GeoSel { entity: "part".into(), feature: FeatureSel::Chain(c.id) })
        .collect();
    assert!(!picks.is_empty(), "the letter has edges");
    let pick = SrcRef::Selection(picks);
    let tp = generated_from(&world, &mut h, pick, carve(LAND, 0.2, false));
    let (letter, land) = cuts(&tp, LAND, origin);
    assert!(letter > 0 && land == 0, "the path cuts the letter and not the land: {letter} / {land}");
    assert!(tp.warnings.is_empty(), "{:?}", tp.warnings);
}

/// The steps of the issue, over MCP.
#[test]
fn verify_over_mcp_names_the_picked_engraved_face() {
    let dir = std::env::temp_dir().join(format!("camcraft-9123-mcp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let stl = dir.join("top.stl");
    pocket_support::write_stl(&block(LAND - 0.2), &stl);
    let (mut s, mut id) = (Server::new(), 0);
    let _ = s.handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {} }));
    call(&mut s, &mut id, "import_model", json!({ "name": "part", "path": stl.display().to_string() }));
    let _ = std::fs::remove_dir_all(&dir);
    call(&mut s, &mut id, "set_stock", json!({ "box": { "dx": 30.0, "dy": 30.0, "dz": LAND } }));
    call(&mut s, &mut id, "add_tool", json!({ "catalog": VBIT }));
    let params = json!({ "top_z": LAND, "bottom_z": LAND - 0.2, "stepdown": 10.0, "flat_clear": false });
    call(&mut s, &mut id, "add_operation", json!({ "kind": "V-Carve", "tool": VBIT, "source": "part", "name": "V1", "params": params }));
    let faces = call(&mut s, &mut id, "list_features", json!({ "model": "part", "kinds": ["faces"] }))["structuredContent"].clone();
    let is_top = |f: &&Value| f["facing"] == json!("up") && f["bounds"]["max"][2].as_f64().is_some_and(|z| (z - LAND).abs() < 1e-6);
    let top = faces["faces"].as_array().into_iter().flatten().find(is_top).unwrap_or_else(|| panic!("a top face: {faces}"));
    call(&mut s, &mut id, "set_operation_geometry", json!({ "operation": "V1", "picks": [{ "model": "part", "id": top["id"] }] }));
    call(&mut s, &mut id, "generate", json!({}));
    let ver = call(&mut s, &mut id, "verify", json!({}))["structuredContent"].clone();
    let found: Vec<&Value> = ver["findings"].as_array().into_iter().flatten().filter(|f| f["kind"] == json!(TAG)).collect();
    assert_eq!(found.len(), 1, "verify names the picked face: {ver}");
    assert_eq!((&found[0]["blocks_post"], &ver["ok"]), (&json!(false), &json!(true)), "and holds no post: {ver}");
}
