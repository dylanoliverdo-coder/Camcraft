//! #8281 r5 pins: a headless camscript (`camcraft-cli script`, `process`,
//! `sim-job`, the exports: all `script::run`) that moves a WCS origin
//! anchored on a stock point says so. The verb's answer names the origin
//! in `origins_moved` (once), and the run's log, which the CLI prints on
//! stdout, names it with its from and to: a `cam.call` stock change, its
//! undo, and a `cam.import` re-import by name alike. A run that moves no
//! anchored origin logs nothing about origins.
//! Provenance: our own fixtures over our own script host and WCS commands.
//!
//! Gate map (#8281): covers app::script::origin_log (the run's origin log),
//! app::mcp::origin_answer (tools::call's origins_moved), app::wcs_origin_watch
//! (OriginWatch::notes).
//! Lane shape (M4.4): all tests here run in seconds.

use camcraft_app::geometry::{Point3, cube};
use camcraft_app::script;
use serde_json::json;

const S1: &str = r#"
var s0 = cam.call("set_stock", { box: { dx: 80, dy: 60, dz: 20 } });
cam.call("set_wcs", { stock_point: { x: "min", y: "min", z: "max" } });
var j0 = cam.call("get_job");
var s = cam.call("set_stock", { box: { dx: 90, dy: 70, dz: 30 } });
var j1 = cam.call("get_job");
var u = cam.call("undo");
var j2 = cam.call("get_job");
({ s0: s0, s: s, u: u, o0: j0.setups[0].wcs.origin, o1: j1.setups[0].wcs.origin, o2: j2.setups[0].wcs.origin })
"#;

/// R5 S1: G54 on the stock's min/min/max point goes [-40,-30,20] ->
/// [-45,-35,30] with the stock and back with the undo; each answer and
/// the log name it.
#[test]
fn a_script_stock_change_and_its_undo_name_the_origin_in_the_answer_and_the_log() {
    let out = script::run(S1);
    assert!(out.ok, "{:?}", out.errors);
    let r = &out.result;
    assert_eq!((&r["o0"], &r["o1"], &r["o2"]), (&json!([-40, -30, 20]), &json!([-45, -35, 30]), &json!([-40, -30, 20])), "{r}");
    assert!(r["s0"].get("origins_moved").is_none(), "no anchor yet, no key: {}", r["s0"]);
    assert_eq!(r["s"]["origins_moved"], json!(["G54"]), "{}", r["s"]);
    assert_eq!(r["u"]["origins_moved"], json!(["G54"]), "{}", r["u"]);
    assert_eq!(
        out.logs,
        vec![
            "cam.call(\"set_stock\"): G54 moved with the stock from X-40.000 Y-30.000 Z20.000 to X-45.000 Y-35.000 Z30.000".to_owned(),
            "cam.call(\"undo\"): G54 moved with the stock from X-45.000 Y-35.000 Z30.000 to X-40.000 Y-30.000 Z20.000".to_owned(),
        ],
        "one line per move, with from and to"
    );
}

/// R5 S1: `cam.import` of a newer model under the same name re-fits the
/// from-model stock and carries G54 on its max corner; the answer and the
/// log name it.
#[test]
fn a_script_reimport_by_name_names_the_origin_in_the_answer_and_the_log() {
    let dir = std::env::temp_dir().join(format!("camcraft-8281-script-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let (first, second) = (dir.join("p1.stl"), dir.join("p2.stl"));
    write_box(&first, [50.0, 30.0, 10.0]);
    write_box(&second, [80.0, 30.0, 12.0]);
    let source = format!(
        r#"
cam.import({first}, "P");
cam.call("set_stock", {{ from_model: "P" }});
cam.call("set_wcs", {{ stock_point: {{ x: "max", y: "max", z: "max" }} }});
var again = cam.import({second}, "P");
({{ again: again, o: cam.call("get_job").setups[0].wcs.origin }})
"#,
        first = json!(first.display().to_string()),
        second = json!(second.display().to_string()),
    );
    let out = script::run(&source);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(out.ok, "{:?}", out.errors);
    assert_eq!(out.result["o"], json!([80, 30, 12]), "on the new max corner: {}", out.result);
    assert_eq!(out.result["again"]["origins_moved"], json!(["G54"]), "{}", out.result["again"]);
    assert_eq!(
        out.logs,
        vec!["cam.import: G54 moved with the stock from X50.000 Y30.000 Z10.000 to X80.000 Y30.000 Z12.000".to_owned()],
        "the re-import is named with from and to"
    );
}

/// An ASCII STL of a box from the origin to `size`.
fn write_box(path: &std::path::Path, size: [f64; 3]) {
    let mesh = cube(Point3::ZERO, Point3::new(size[0], size[1], size[2]));
    let mut text = String::from("solid part\n");
    for t in mesh.facets.iter() {
        text.push_str(" facet normal 0 0 0\n  outer loop\n");
        for p in [t.a, t.b, t.c] {
            text.push_str(&format!("   vertex {} {} {}\n", p.x, p.y, p.z));
        }
        text.push_str("  endloop\n endfacet\n");
    }
    text.push_str("endsolid part\n");
    std::fs::write(path, text).expect("write stl");
}
