//! #5781 (reopen): a project saved before the fix of the typed entry point
//! under a WCS yaw holds a cached pocket that plunges at the turned place.
//! The fix bumps the generator-output version (#3704), so that cache reads
//! Stale when the project opens, the post refuses it, and the path
//! generated again plunges where the user typed the point.
//!
//! Gate map (#5781): covers app::operation (stamp, predrilled_typed),
//! app::project (save/open of the cache and its stamp), app::posting.
//! Provenance: our own fixtures and staleness design; no vendor material.

use super::*;

/// The stamp that the yaw-90 project of [`saved`] with the typed point at
/// world (4, 0) carried under generator-output version 3, the last version
/// before the fix: captured on that version with this file's own fixture.
const STAMP_BEFORE_5781: u64 = 2_031_020_164_660_549_542;

fn op(file: &mut Value) -> &mut Value {
    let entities = file["entities"].as_array_mut().expect("entities");
    let e = entities.iter_mut().find(|e| e["name"] == "P1").expect("P1 is saved");
    &mut e["operation"]
}

/// The saved text of the yaw-90 pocket with the typed point at world
/// `(x, y)`, generated on this build.
fn saved(x: f64, y: f64) -> Value {
    let (world, mut h) = yawed(0.0, 0.0, 90.0, TypedHole { x, y, ..hole() });
    let _ = generate(&world, &mut h, "P1");
    serde_json::from_str(&camcraft_app::project::save_text(&world).expect("save")).expect("json")
}

/// The XY of the first descent to the pocket floor in the cache of `world`.
fn first_floor_plunge(world: &World) -> Option<(f64, f64)> {
    let e = model::find_by_name(world, "P1").expect("op");
    let tp = model::toolpath_of(world, &e)?;
    tp.path
        .moves
        .iter()
        .find(|m| m.kind == MoveKind::Plunge && (m.to.z - FLOOR).abs() < 1e-6)
        .map(|m| (m.to.x, m.to.y))
}

fn near(p: Option<(f64, f64)>, x: f64, y: f64) -> bool {
    p.is_some_and(|(px, py)| (px - x).abs() < 1e-6 && (py - y).abs() < 1e-6)
}

#[test]
fn a_cache_saved_before_the_fix_must_be_generated_again_before_it_posts() {
    let mut file = saved(4.0, 0.0);
    let fresh = op(&mut file)["stamp"].clone();
    eprintln!("#5781 stamp of the fixture on this build: {fresh}");
    // The cache the old build wrote: it planned the world point (4, 0) as a
    // point of the turned frame, which is the path of world (0, 4) now.
    let mut old = saved(0.0, 4.0);
    op(&mut file)["cache"] = op(&mut old)["cache"].clone();
    op(&mut file)["stamp"] = STAMP_BEFORE_5781.into();

    let reopened = new_world();
    camcraft_app::project::open(&reopened, &file.to_string()).expect("the old project opens");
    let at = first_floor_plunge(&reopened);
    assert!(near(at, 0.0, 4.0), "the old cache plunges at the turned place X0 Y4: {at:?}");
    let e = model::find_by_name(&reopened, "P1").expect("op");
    let status = camcraft_app::operation::status_of(&reopened, &e);
    let nc = std::env::temp_dir().join(format!("camcraft-typed-reopen-{}.nc", std::process::id()));
    let posted = posting::post_script(&reopened, &nc, FANUC).map(|p| p.program);
    let _ = std::fs::remove_file(&nc);
    let plunge = posted.as_ref().ok().and_then(|t| t.lines().map(str::trim).find(|l| l.contains("Z-8. F200.")));
    assert_eq!(status, OpStatus::Stale, "the old cache must read Stale; it posts {plunge:?}");
    assert_ne!(fresh, Value::from(STAMP_BEFORE_5781), "the fix moves the stamp of the fixture");
    let why = posted.expect_err("a stale cache never posts");
    assert!(why.contains("P1") && why.contains("regenerate"), "{why}");

    let mut h = History::default();
    let t = generate(&reopened, &mut h, "P1");
    assert_eq!(camcraft_app::operation::status_of(&reopened, &e), OpStatus::Ok);
    assert!(noted(&t, "down the pre-drilled hole at (4.000, 0.000)"), "{:?}", t.notes);
    let at = first_floor_plunge(&reopened);
    assert!(near(at, 4.0, 0.0), "generated again, the hole is world X4 Y0: {at:?}");
    let text = posting::post_script(&reopened, &nc, FANUC).map(|p| p.program).unwrap_or_else(|e| panic!("posts: {e}"));
    let _ = std::fs::remove_file(&nc);
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    assert!(lines.contains(&"G01 X4. Y0. Z-8. F200."), "the plunge posts at X4 Y0\n{text}");
    assert!(!lines.contains(&"G01 X0. Y4. Z-8. F200."), "never at the turned place\n{text}");
}
