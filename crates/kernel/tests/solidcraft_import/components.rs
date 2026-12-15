//! #6707: SolidCraft keeps the body of a component (a linked design, a
//! placed copy, a moved component) once, in the component's own frame, and
//! its placements in `document.json` `occurrences`. The reader does not
//! apply them, so it refuses such a body by name. It never imports the body
//! at another place. A body of the design's root (component 0) imports as
//! before. SolidCraft places the box two times (at x 0 and x 60) in
//! `sc_component_linked_twice.sc`, and 20 mm up in the two
//! `sc_component_moved` designs. In each one the cached body is the box at
//! the origin.
//! Provenance: our own designs, made for this test with solidcraft-cli
//! command scripts. The box "Plate" is `solid.box` 40 x 30 x 10 mm at the
//! origin. `sc_root_box_0_62.sc` is that box (0.62.0).
//! `sc_component_linked_twice.sc` links it two times with
//! `component.insert_design`, at x 0 and (`reuse`) at x 60 (0.62.0).
//! `sc_component_moved.sc` (0.62.0) and `sc_component_moved_0_50.sc`
//! (0.50.0) move it into a new component with `component.create` and
//! `component.move_bodies`, then `occurrence.move` it by z 20.

use serde_json::json;

use super::names::FINAL;
use super::{import, refused};
use crate::sc_util::Parts;

fn fixture(name: &str) -> Vec<u8> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/models")
        .join(name);
    match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) => panic!("{}: {e}", path.display()),
    }
}

#[test]
fn a_body_in_a_component_is_refused_by_name() {
    for name in [
        "sc_component_linked_twice.sc",
        "sc_component_moved.sc",
        "sc_component_moved_0_50.sc",
    ] {
        refused(
            name,
            &fixture(name),
            "the final body 'Plate' is in a component (an assembly, a linked design or a placed \
             copy): its placement is not imported yet",
        );
    }
}

#[test]
fn a_root_body_of_the_same_release_imports_where_the_design_has_it() {
    let i = match import(&fixture("sc_root_box_0_62.sc")) {
        Ok(i) => i,
        Err(e) => panic!("sc_root_box_0_62.sc: {e}"),
    };
    assert_eq!(i.solid.name, "Plate");
    let (lo, hi) = (i.solid.measure.min, i.solid.measure.max);
    let want = [40.0, 30.0, 10.0];
    for a in 0..3 {
        assert!(lo[a].abs() < 1e-6, "min {lo:?}, want the origin");
        assert!(
            (hi[a] - want[a]).abs() < 1e-6,
            "max {hi:?}, want {want:?} mm"
        );
    }
}

#[test]
fn a_model_body_with_another_component_or_no_count_is_refused() {
    let p = Parts::sample();
    for (case, value, want) in [
        (
            "component 1",
            Some(json!(1)),
            "the final body 'Body1' is in a component",
        ),
        (
            "component 7",
            Some(json!(7)),
            "the final body 'Body1' is in a component",
        ),
        (
            "text",
            Some(json!("0")),
            "the final body names no component",
        ),
        (
            "negative",
            Some(json!(-1)),
            "the final body names no component",
        ),
        ("missing", None, "the final body names no component"),
    ] {
        let mut c = p.clone();
        c.manifest(|m| match &value {
            Some(v) => m["model"]["model_bodies"][FINAL]["component"] = v.clone(),
            None => {
                if let Some(o) = m["model"]["model_bodies"][FINAL].as_object_mut() {
                    o.remove("component");
                }
            }
        });
        refused(case, &c.build(), want);
    }
}
