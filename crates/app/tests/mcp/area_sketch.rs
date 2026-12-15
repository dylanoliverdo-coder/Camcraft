//! #5605: an include / exclude area boundary taken from the closed chains
//! of a placed DXF profile, over the MCP tools. A 2D Pocket and a Face
//! each keep the tool out of an excluded closed sketch chain (every cut
//! segment, arcs included, clipped against the loop grown by the tool
//! radius), the boundary's stamp follows the profile's placement, and an
//! open sketch chain is refused by name before anything reaches the
//! History.
//!
//! Provenance: our own tests over our own tools; the DXF text is
//! hand-built from Autodesk's public ASCII DXF group conventions.
//!
//! Gate map (M4.4): covers app::mcp (area, pick), app::operation
//! (boundary_sketch, boundary_picks, boundary_ctx), app::commands
//! (operation gates).

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::mcp::Server;
use camcraft_app::world::new_world;
use camcraft_app::{model, project};

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The clamp loop in drawing coordinates: x0, y0, x1, y1.
const CLAMP: [f64; 4] = [-8.0, -8.0, 8.0, 8.0];
/// A clamp strip across the stock's +Y edge (the stock spans y -40..40):
/// the shape a Face can stay out of, since Face clears the bounding band
/// of its area and refuses an exclude inside that band by name.
const STRIP: [f64; 4] = [-75.0, 25.0, 75.0, 50.0];

fn tmp_dir(tag: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("camcraft-mcp-area-sketch-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("temp dir");
    p
}

/// A closed 100 x 60 outline, a closed 16 x 16 clamp square inside it,
/// the clamp strip and a loose line - centred on the drawing origin.
fn write_dxf(dir: &Path) -> String {
    let rect = |layer: &str, x0: f64, y0: f64, x1: f64, y1: f64| {
        format!("0\nLWPOLYLINE\n8\n{layer}\n90\n4\n70\n1\n10\n{x0}\n20\n{y0}\n10\n{x1}\n20\n{y0}\n10\n{x1}\n20\n{y1}\n10\n{x0}\n20\n{y1}\n")
    };
    let text = format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{}{}{}\
         0\nLINE\n8\nmarks\n10\n20\n20\n20\n11\n35\n21\n20\n0\nENDSEC\n0\nEOF\n",
        rect("outline", -50.0, -30.0, 50.0, 30.0),
        rect("clamp", CLAMP[0], CLAMP[1], CLAMP[2], CLAMP[3]),
        rect("strip", STRIP[0], STRIP[1], STRIP[2], STRIP[3]),
    );
    let path = dir.join("fence.dxf");
    std::fs::write(&path, text).expect("write dxf");
    path.display().to_string()
}

struct Client {
    server: Server,
    next: i64,
}

impl Client {
    fn call(&mut self, name: &str, args: Value) -> (bool, Value) {
        let id = self.next;
        self.next += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } });
        let reply = self.server.handle(&msg).expect("a request gets a response");
        let result = &reply["result"];
        let is_err = result["isError"] == json!(true);
        let body = if is_err { result["content"][0]["text"].clone() } else { result["structuredContent"].clone() };
        (is_err, body)
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        let (err, body) = self.call(name, args);
        assert!(!err, "{name} refused: {body}");
        body
    }

    fn refused(&mut self, name: &str, args: Value) -> String {
        let (err, body) = self.call(name, args);
        assert!(err, "{name} should have refused, got {body}");
        body.as_str().unwrap_or_default().to_owned()
    }

    fn status(&mut self, op: &str) -> String {
        let job = self.ok("get_job", json!({}));
        let ops = job["operations"].as_array().cloned().unwrap_or_default();
        let row = ops.iter().find(|o| o["name"] == json!(op)).unwrap_or_else(|| panic!("no op {op}: {job}"));
        row["status"].as_str().unwrap_or_default().to_owned()
    }
}

/// The fixture: a sheet stock, an end mill, the profile placed with its
/// origin at the stock's top centre, and the profile's chains by layer.
struct Fixture {
    dir: PathBuf,
    c: Client,
    outline: String,
    clamp: String,
    strip: String,
    marks: String,
    radius: f64,
    /// Drawing origin in the toolpath's XY.
    origin: [f64; 2],
}

fn fixture(tag: &str) -> Fixture {
    let dir = tmp_dir(tag);
    let mut c = Client { server: Server::new(), next: 1 };
    c.ok("set_stock", json!({ "box": { "dx": 120.0, "dy": 80.0, "dz": 6.0 } }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c.ok("import_dxf", json!({ "path": write_dxf(&dir), "name": "fence" }));
    let features = c.ok("list_features", json!({ "model": "fence" }));
    let chain = |layer: &str| -> String {
        features["chains"].as_array().into_iter().flatten()
            .find(|ch| ch["layer"] == json!(layer))
            .and_then(|ch| ch["id"].as_str())
            .unwrap_or_else(|| panic!("no chain on {layer}: {features}"))
            .to_owned()
    };
    let (outline, clamp, strip, marks) = (chain("outline"), chain("clamp"), chain("strip"), chain("marks"));
    let job = c.ok("get_job", json!({}));
    let dia = job["tools"][0]["definition"]["diameter"].as_f64().unwrap_or_else(|| panic!("tool diameter: {job}"));
    let placed = &job["profiles"][0]["placement"];
    let origin = [placed["x"].as_f64().unwrap_or(0.0), placed["y"].as_f64().unwrap_or(0.0)];
    Fixture { dir, c, outline, clamp, strip, marks, radius: dia / 2.0, origin }
}

fn pick(id: &str) -> Value {
    json!({ "model": "fence", "id": id })
}

fn exclude(id: &str) -> Value {
    json!({ "extra": [{ "mode": "exclude", "picks": [pick(id)] }] })
}

/// The op's cached toolpath, read back through a saved project.
fn path_of(f: &mut Fixture, op: &str) -> Toolpath {
    let g = f.c.ok("generate", json!({ "name": op }));
    assert_eq!(g["generated"][0]["status"], json!("ok"), "{g}");
    let file = f.dir.join(format!("{op}.camproj"));
    f.c.ok("save_project", json!({ "path": file.display().to_string() }));
    let w = new_world();
    project::load(&w, &file).expect("load project");
    let e = model::find_by_name(&w, op).expect("op entity");
    model::toolpath_of(&w, &e).expect("cached toolpath").path
}

/// A drawing rectangle in the toolpath's XY, grown by `grow`.
fn placed(f: &Fixture, r: [f64; 4], grow: f64) -> [f64; 4] {
    [f.origin[0] + r[0] - grow, f.origin[1] + r[1] - grow, f.origin[0] + r[2] + grow, f.origin[1] + r[3] + grow]
}

/// The clamp square in the toolpath's XY, grown by `grow`.
fn square(f: &Fixture, grow: f64) -> [f64; 4] {
    placed(f, CLAMP, grow)
}

/// A 2D Pocket on the outline chain, its heights from the stock top
/// (the setup has no solid to measure from).
fn add_pocket(f: &mut Fixture) {
    f.c.ok("add_operation", json!({
        "kind": "2D Pocket",
        "tool": "EM-0400-2FL",
        "name": "Pocket",
        "params": {
            "top_z": { "reference": "top_of_stock", "offset": 0.0 },
            "bottom_z": { "reference": "top_of_stock", "offset": -2.0 }
        }
    }));
    f.c.ok("set_operation_geometry", json!({ "operation": "Pocket", "picks": [pick(&f.outline)] }));
}

/// Liang-Barsky: does the segment a-b meet the closed rectangle `r`?
fn segment_meets(a: (f64, f64), b: (f64, f64), r: [f64; 4]) -> bool {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (p, q) in [(-dx, a.0 - r[0]), (dx, r[2] - a.0), (-dy, a.1 - r[1]), (dy, r[3] - a.1)] {
        if p == 0.0 {
            if q < 0.0 {
                return false;
            }
        } else {
            let t = q / p;
            if p < 0.0 { t0 = t0.max(t) } else { t1 = t1.min(t) }
        }
    }
    t0 <= t1
}

fn point_to_segment(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

fn point_to_rect(p: (f64, f64), r: [f64; 4]) -> f64 {
    let dx = (r[0] - p.0).max(p.0 - r[2]).max(0.0);
    let dy = (r[1] - p.1).max(p.1 - r[3]).max(0.0);
    dx.hypot(dy)
}

/// The exact distance from the segment a-b to the rectangle `r`: zero
/// when they meet, else the nearest of the segment's ends to the
/// rectangle and the rectangle's corners to the segment.
fn segment_to_rect(a: (f64, f64), b: (f64, f64), r: [f64; 4]) -> f64 {
    if segment_meets(a, b, r) {
        return 0.0;
    }
    [(r[0], r[1]), (r[2], r[1]), (r[2], r[3]), (r[0], r[3])]
        .into_iter()
        .map(|c| point_to_segment(c, a, b))
        .fold(point_to_rect(a, r).min(point_to_rect(b, r)), f64::min)
}

/// Every cutting move (feeds and plunges, arcs as chords) as XY segments.
fn cut_segments(path: &Toolpath) -> Vec<((f64, f64), (f64, f64))> {
    path.moves.iter()
        .filter(|m| matches!(m.kind, MoveKind::Feed | MoveKind::Plunge))
        .flat_map(|m| m.chords(0.01))
        .map(|(a, b)| ((a.x, a.y), (b.x, b.y)))
        .collect()
}

/// The tool centre's nearest approach to the rectangle `r` over every cut.
fn clearance(path: &Toolpath, r: [f64; 4]) -> f64 {
    cut_segments(path).iter().map(|&(a, b)| segment_to_rect(a, b, r)).fold(f64::INFINITY, f64::min)
}

#[test]
fn pocket_exclude_from_a_closed_sketch_chain_keeps_the_tool_out_of_the_loop() {
    let mut f = fixture("pocket");
    add_pocket(&mut f);
    let base = path_of(&mut f, "Pocket");
    assert_eq!(clearance(&base, square(&f, 0.0)), 0.0, "without the exclude the pocket clears the clamp zone");

    f.c.ok("set_operation_area", json!({ "operation": "Pocket", "area": exclude(&f.clamp) }));
    let fenced = path_of(&mut f, "Pocket");
    let gap = clearance(&fenced, square(&f, 0.0));
    assert!(gap >= f.radius - 0.05, "a cut comes {gap} mm from the excluded clamp loop - the tool enters it");
    // Not offset twice: the tool rides within a radius + 1 mm of the loop.
    assert!(gap <= f.radius + 1.0, "the nearest cut is {gap} mm off - the exclusion is offset more than once");
    let tools = f.c.server.handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "tools/list" })).expect("tool list");
    let schema = tools.to_string();
    assert!(schema.contains("closed sketch chains"), "the extra.picks schema names sketch chains");
    std::fs::remove_dir_all(&f.dir).expect("remove fixture");
}

#[test]
fn face_exclude_from_a_closed_sketch_chain_keeps_the_tool_out_of_the_loop() {
    let mut f = fixture("face");
    f.c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0400-2FL", "name": "Facing" }));
    let base = path_of(&mut f, "Facing");
    let strip = placed(&f, STRIP, 0.0);
    assert_eq!(clearance(&base, strip), 0.0, "without the exclude the face passes over the clamp strip");

    for id in [f.strip.clone(), "sketch_layer:strip".to_owned()] {
        f.c.ok("set_operation_area", json!({ "operation": "Facing", "area": exclude(&id) }));
        let fenced = path_of(&mut f, "Facing");
        let gap = clearance(&fenced, strip);
        assert!(gap >= f.radius - 0.05, "{id}: a cut comes {gap} mm from the excluded clamp strip - the tool enters it");
        // Not offset twice: the last row runs within a radius + 1 mm of
        // the strip (a second offset would add a radius, 2 mm).
        assert!(gap <= f.radius + 1.0, "{id}: the nearest cut is {gap} mm off - the exclusion is offset more than once");
    }
    // An exclude inside Face's band is refused by name, never cut through.
    f.c.ok("set_operation_area", json!({ "operation": "Facing", "area": exclude(&f.clamp) }));
    let why = f.c.refused("generate", json!({ "name": "Facing" }));
    assert!(why.contains("crosses"), "{why}");
    std::fs::remove_dir_all(&f.dir).expect("remove fixture");
}

#[test]
fn a_sketch_boundary_stamp_follows_the_profile() {
    let mut f = fixture("stamp");
    add_pocket(&mut f);
    f.c.ok("set_operation_area", json!({ "operation": "Pocket", "area": exclude(&f.clamp) }));
    let g = f.c.ok("generate", json!({ "name": "Pocket" }));
    assert_eq!(g["generated"][0]["status"], json!("ok"), "{g}");
    assert_eq!(f.c.status("Pocket"), "ok", "a fresh path with a sketch boundary reads Ok");
    let to = [f.origin[0] + 5.0, f.origin[1]];
    f.c.ok("move_dxf_profile", json!({ "name": "fence", "position": to }));
    assert_eq!(f.c.status("Pocket"), "stale", "moving the boundary's profile stales the path");
    f.c.ok("undo", json!({}));
    assert_eq!(f.c.status("Pocket"), "ok", "undoing the move restores the stamp");
    std::fs::remove_dir_all(&f.dir).expect("remove fixture");
}

#[test]
fn an_open_sketch_chain_in_an_area_boundary_is_refused_by_name() {
    let mut f = fixture("open");
    f.c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0400-2FL", "name": "Facing" }));
    let before = f.c.ok("get_job", json!({}))["operations"][0].clone();
    let why = f.c.refused("set_operation_area", json!({ "operation": "Facing", "area": exclude(&f.marks) }));
    assert!(why.contains("open chain") && why.contains("marks"), "{why}");
    assert_eq!(f.c.ok("get_job", json!({}))["operations"][0], before, "nothing reached the History");
    std::fs::remove_dir_all(&f.dir).expect("remove fixture");
}

#[test]
fn an_include_from_a_closed_sketch_chain_adds_its_loop_to_a_pocket() {
    let mut f = fixture("include");
    add_pocket(&mut f);
    let top = |path: &Toolpath| cut_segments(path).iter().flat_map(|&(a, b)| [a.1, b.1]).fold(f64::NEG_INFINITY, f64::max);
    let outline_top = f.origin[1] + 30.0;
    let base = path_of(&mut f, "Pocket");
    assert!(top(&base) <= outline_top, "without the include the pocket stays inside its outline");
    // An include adds its area to the pocket's: the strip past the outline is cleared too.
    let include = json!({ "extra": [{ "mode": "include", "picks": [pick(&f.strip)] }] });
    f.c.ok("set_operation_area", json!({ "operation": "Pocket", "area": include }));
    let grown = path_of(&mut f, "Pocket");
    assert!(top(&grown) > outline_top + 1.0, "the included strip is not pocketed: top cut at y {}", top(&grown));
    std::fs::remove_dir_all(&f.dir).expect("remove fixture");
}

#[test]
fn a_sketch_exclude_lands_on_a_moved_profile_in_an_offset_rotated_work_frame() {
    let mut f = fixture("moved");
    f.c.ok("move_dxf_profile", json!({ "name": "fence", "position": [17.0, 9.0] }));
    // The work frame offset and turned 30 degrees about Z against the world.
    f.c.ok("set_wcs", json!({ "origin": [20.0, 10.0, 6.0], "rotation": [0.0, 0.0, 0.258_819_045_1, 0.965_925_826_3] }));
    let placed_at = f.c.ok("get_job", json!({}))["profiles"][0]["placement"].clone();
    f.origin = [placed_at["x"].as_f64().expect("x"), placed_at["y"].as_f64().expect("y")];
    assert_eq!(f.origin, [17.0, 9.0], "the profile sits off the origin");
    add_pocket(&mut f);
    f.c.ok("set_operation_area", json!({ "operation": "Pocket", "area": exclude(&f.clamp) }));
    let fenced = path_of(&mut f, "Pocket");
    let gap = clearance(&fenced, square(&f, 0.0));
    assert!(gap >= f.radius - 0.05, "a cut comes {gap} mm from the moved clamp loop - the tool enters it");
    assert!(gap <= f.radius + 1.0, "the nearest cut is {gap} mm off the moved clamp loop - the exclude landed elsewhere");
    std::fs::remove_dir_all(&f.dir).expect("remove fixture");
}

/// An 80 x 50 x 6 box under the stock top, as ASCII STL.
fn write_box_stl(path: &Path) {
    let c = [(-40.0, -25.0, 0.0), (40.0, -25.0, 0.0), (40.0, 25.0, 0.0), (-40.0, 25.0, 0.0),
        (-40.0, -25.0, 6.0), (40.0, -25.0, 6.0), (40.0, 25.0, 6.0), (-40.0, 25.0, 6.0)];
    let faces = [[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7], [0, 1, 5], [0, 5, 4],
        [1, 2, 6], [1, 6, 5], [2, 3, 7], [2, 7, 6], [3, 0, 4], [3, 4, 7]];
    let mut t = String::from("solid part\n");
    for tri in faces {
        t.push_str("facet normal 0 0 0\nouter loop\n");
        for k in tri {
            let (x, y, z) = c[k];
            t.push_str(&format!("vertex {x} {y} {z}\n"));
        }
        t.push_str("endloop\nendfacet\n");
    }
    t.push_str("endsolid part\n");
    std::fs::write(path, t).expect("write stl");
}

#[test]
fn a_sketch_boundary_in_a_turned_setup_is_refused_by_name() {
    let mut f = fixture("turned");
    let stl = f.dir.join("part.stl");
    write_box_stl(&stl);
    f.c.ok("import_model", json!({ "path": stl.display().to_string(), "name": "part" }));
    f.c.ok("add_setup", json!({}));
    f.c.ok("turn_part", json!({ "deg": [0.0, 0.0, 90.0], "pivot": "part_centre" }));
    f.c.ok("move_dxf_profile", json!({ "name": "fence", "position": [17.0, 9.0] }));
    f.c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0400-2FL", "name": "Facing" }));
    let why = f.c.refused("set_operation_area", json!({ "operation": "Facing", "area": exclude(&f.strip) }));
    assert!(why.contains("turns its part") && why.contains("DXF sketch boundary"), "{why}");
    std::fs::remove_dir_all(&f.dir).expect("remove fixture");
}
