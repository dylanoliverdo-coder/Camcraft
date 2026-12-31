//! #5776: one 90 degree head spots and chamfers under one tool number.
//! The made-up case of #897 (a 60 x 40 x 30 block, one hole on its top
//! with a 0.5 mm chamfered mouth): one chamfer mill, numbered 6, spots
//! the hole in a Drill operation (Spot, and Auto), a drill drills it, the
//! same chamfer mill breaks the rim in a 2D Chamfer, and the post calls
//! T6 for the spot and for the chamfer. A flat-tip chamfer mill is
//! refused by name; a drill cycle with the chamfer mill is refused at
//! the hole; a new Drill is offered a hole tool before a chamfer mill.
//!
//! Provenance: our own fixture (the case's numbers) and our own post
//! stream; no vendor material consulted.
//!
//! Gate map (#5776): covers app::operation (tool_law, tool_gate, the
//! Drill generation), motion::drilling (spot_cone), app::posting.

use std::f64::consts::TAU;
use std::fmt::Write as _;
use std::path::Path;

use camcraft_app::mcp::Server;
use serde_json::{Value, json};

const N: usize = 48;
/// The block's half sizes, its top and the hole's floor.
const X: f64 = 30.0;
const Y: f64 = 20.0;
const TOP: f64 = 30.0;
const FLOOR: f64 = 20.0;
/// The hole's wall (circumradius, so the 48-gon holds a D6 drill) and
/// its mouth's 0.5 x 45 degree chamfer.
const R: f64 = 3.02;
const CH: f64 = 0.5;

struct Client {
    server: Server,
    id: i64,
}

impl Client {
    fn new() -> Self {
        let mut c = Self { server: Server::new(), id: 1 };
        c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
        c
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": self.id, "method": method, "params": params });
        self.server.handle(&msg).expect("a request gets a response")
    }

    fn call(&mut self, name: &str, args: Value) -> (bool, Value) {
        let reply = self.request("tools/call", json!({ "name": name, "arguments": args }));
        let result = &reply["result"];
        let err = result["isError"] == json!(true);
        (err, if err { result["content"][0]["text"].clone() } else { result["structuredContent"].clone() })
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
}

/// The block's top, its hole's chamfer, wall and floor, and its sides.
fn block_stl() -> String {
    type P = [f64; 3];
    let mut tris: Vec<[P; 3]> = Vec::new();
    let at = |r: f64, a: f64, z: f64| [r * a.cos(), r * a.sin(), z];
    // The rim point straight out from the axis at angle `a`.
    let rim = |a: f64| {
        let (c, s) = (a.cos(), a.sin());
        let t = (X / c.abs()).min(Y / s.abs());
        [c * t, s * t, TOP]
    };
    let corners = [[X, Y], [-X, Y], [-X, -Y], [X, -Y]].map(|[x, y]| (y.atan2(x).rem_euclid(TAU), [x, y, TOP]));
    for i in 0..N {
        let (a0, a1) = (TAU * i as f64 / N as f64 + 0.01, TAU * (i + 1) as f64 / N as f64 + 0.01);
        let (c0, c1) = (at(R + CH, a0, TOP), at(R + CH, a1, TOP));
        let mut ring = vec![rim(a0)];
        ring.extend(corners.iter().filter(|(a, _)| *a > a0.rem_euclid(TAU) && *a < a1.rem_euclid(TAU)).map(|(_, p)| *p));
        ring.push(rim(a1));
        tris.extend(ring.windows(2).map(|w| [c0, w[0], w[1]]));
        tris.push([c0, rim(a1), c1]);
        let (m0, m1) = (at(R, a0, TOP - CH), at(R, a1, TOP - CH));
        let (b0, b1) = (at(R, a0, FLOOR), at(R, a1, FLOOR));
        tris.extend([[c0, c1, m1], [c0, m1, m0], [m0, m1, b1], [m0, b1, b0], [[0.0, 0.0, FLOOR], b0, b1]]);
    }
    let v = |i: usize| [if i & 1 == 1 { X } else { -X }, if i & 2 == 2 { Y } else { -Y }, if i & 4 == 4 { TOP } else { 0.0 }];
    for q in [[0, 2, 3, 1], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]] {
        tris.extend([[v(q[0]), v(q[1]), v(q[2])], [v(q[0]), v(q[2]), v(q[3])]]);
    }
    let mut s = String::from("solid block\n");
    for t in tris {
        s.push_str(" facet normal 0 0 0\n  outer loop\n");
        for p in t {
            let _ = writeln!(s, "   vertex {} {} {}", p[0], p[1], p[2]);
        }
        s.push_str("  endloop\n endfacet\n");
    }
    s + "endsolid block\n"
}

/// The hole's mouth edge as a drawn circle (the rim the chamfer breaks).
const RING: &str = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nCIRCLE\n8\nring\n10\n0\n20\n0\n30\n30\n40\n3\n0\nENDSEC\n0\nEOF\n";

/// The #897 head's numbers, as the case script states them.
fn def(kind: &str, extra: Value) -> Value {
    let mut d = json!({ "kind": kind, "diameter": 10, "tip_angle": 90, "flutes": 2, "flute_len": 5, "shank_d": 10, "shank_len": 30,
        "corner_r": 0, "nose_radius": 0, "width": 0, "pitch": 0, "holder_d": 50, "holder_len": 60,
        "material_group": "aluminum", "tool_material": "carbide", "rpm": 3000, "feed": 250 });
    if let (Some(d), Some(e)) = (d.as_object_mut(), extra.as_object()) {
        d.extend(e.clone());
    }
    d
}

fn fixed(z: f64) -> Value {
    json!({ "reference": "fixed", "offset": z })
}

fn drill_op(name: &str, tool: &str, cycle: &str, bottom: Option<f64>) -> Value {
    let mut params = json!({ "cycle": cycle, "feed": 250, "plunge_feed": 250, "clearance_z": fixed(60.0),
        "retract_z": fixed(33.0), "top_z": fixed(33.0),
        "holes": [{ "xy": [0, 0], "radius": 3.0, "entry_z": TOP, "floor_z": FLOOR, "through": false, "stepped": false }] });
    if let Some(z) = bottom {
        params["bottom_z"] = fixed(z);
    }
    json!({ "kind": "Drill", "name": name, "tool": tool, "source": "BLOCK", "params": params })
}

/// The case up to its tools: the block, its setup and stock, the head as
/// tool 6, a D6 drill and a flat-tip chamfer mill.
fn case(dir: &Path) -> Client {
    std::fs::write(dir.join("block.stl"), block_stl()).expect("write the block");
    std::fs::write(dir.join("ring.dxf"), RING).expect("write the ring");
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": dir.join("block.stl").display().to_string(), "name": "BLOCK" }));
    c.ok("add_setup", json!({ "name": "S0" }));
    c.ok("fit_stock", json!({ "shape": "box", "sides": [1, 1, 1, 1, 0, 1] }));
    c.ok("set_wcs", json!({ "origin": [0, 0, 0] }));
    c.ok("add_tool", json!({ "name": "SPOT 90 D10", "holder": "none", "definition": def("taper", json!({})) }));
    c.ok("set_tool_number", json!({ "tool": "SPOT 90 D10", "number": 6 }));
    let drill = def("drill", json!({ "diameter": 6, "tip_angle": 118, "flute_len": 30, "shank_d": 6 }));
    c.ok("add_tool", json!({ "name": "DRILL D6", "holder": "none", "definition": drill }));
    let flat = def("taper", json!({ "tip_form": "flat", "tip_diameter": 2 }));
    c.ok("add_tool", json!({ "name": "FLAT 90 D10", "holder": "none", "definition": flat }));
    c
}

/// The posted program's operation blocks, by operation name.
fn blocks(nc: &str) -> Vec<(String, String)> {
    nc.split("(OPERATION: ")
        .skip(1)
        .map(|b| (b.split(" - ").next().unwrap_or_default().to_owned(), b.to_owned()))
        .collect()
}

#[test]
fn one_head_spots_and_chamfers_under_one_tool_number() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let mut c = case(dir.path());
    c.ok("add_operation", drill_op("SPOT", "SPOT 90 D10", "spot", Some(28.0)));
    // Auto with the chamfer mill spots, to the dimple and not the floor.
    c.ok("add_operation", drill_op("SPOT AUTO", "SPOT 90 D10", "auto", None));
    c.ok("add_operation", drill_op("DRILL", "DRILL D6", "peck", Some(FLOOR)));
    c.ok("import_dxf", json!({ "path": dir.path().join("ring.dxf").display().to_string(), "name": "RING", "units": "mm" }));
    let chamfer = json!({ "width": 0.5, "angle_deg": 45, "side": "inside", "top_z": fixed(TOP), "feed": 400, "plunge_feed": 300, "clearance_z": fixed(60.0) });
    c.ok("add_operation", json!({ "kind": "2D Chamfer", "name": "CHAMFER", "tool": "SPOT 90 D10", "source": "RING", "params": chamfer }));
    c.ok("generate", json!({}));
    // The stock and the gouge check read the chamfer mill's cone in the
    // spot: a 10 mm disc plunged 2 mm would cut the 7 mm mouth.
    let verify = c.ok("verify", json!({}));
    assert_eq!(verify["ok"], json!(true), "{verify}");
    assert_eq!(verify["findings"], json!([]), "{verify}");
    let nc = dir.path().join("out.nc");
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    let text = std::fs::read_to_string(&nc).expect("the program");
    let ops = blocks(&text);
    let names: Vec<&str> = ops.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["SPOT", "SPOT AUTO", "DRILL", "CHAMFER"], "{text}");
    for (name, block) in &ops {
        let t = if name == "DRILL" { "T01 M6" } else { "T06 M6" };
        assert!(block.contains(t), "{name} calls {t}:\n{block}");
    }
    for name in ["SPOT", "SPOT AUTO"] {
        let block = &ops.iter().find(|(n, _)| n == name).expect("the spot").1;
        assert!(block.contains("G81 X0. Y0. Z28. R33."), "{name} spots 2 mm deep:\n{block}");
    }
    let words: std::collections::BTreeSet<&str> = text.split_whitespace().filter(|w| w.starts_with('T') && w.len() == 3).collect();
    assert_eq!(words.into_iter().collect::<Vec<_>>(), ["T01", "T06"], "one number for the head:\n{text}");
}

#[test]
fn a_flat_tip_and_a_drill_cycle_are_refused_by_name() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let mut c = case(dir.path());
    let why = c.refused("add_operation", drill_op("FLAT SPOT", "FLAT 90 D10", "spot", Some(28.0)));
    assert!(why.contains("'FLAT 90 D10' has a flat tip") && why.contains("Drill"), "{why}");
    c.ok("add_operation", drill_op("BAD DRILL", "SPOT 90 D10", "drill", Some(28.0)));
    let why = c.refused("generate", json!({ "name": "BAD DRILL" }));
    assert!(why.contains("a chamfer mill only spots: a Drill cycle at (0, 0)"), "{why}");
}

#[test]
fn a_new_drill_is_offered_a_hole_tool_before_a_chamfer_mill() {
    use camcraft_app::commands::{AddTool, History};
    use camcraft_app::operation::{OpType, tool_gate};
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    for (name, cat) in [("A DRILL", "DR-0400"), ("Z CHAMFER", "CM-0600-90")] {
        let Some((_, t)) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == cat) else {
            panic!("the catalog has {cat}");
        };
        h.execute(&world, AddTool::new(&world, name, t).unwrap_or_else(|e| panic!("{name}: {e}")));
    }
    let fit = tool_gate::fitting_tools(&world, OpType::Drill.info());
    assert_eq!(fit, ["Z CHAMFER", "A DRILL"], "the quick-add mounts the last: a hole tool");
}
