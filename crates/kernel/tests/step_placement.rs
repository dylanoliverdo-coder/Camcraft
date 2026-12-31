//! #6707: an assembly STEP file keeps a part's solid once, in the part's own
//! frame, and places it by its occurrences. The reader does not apply those
//! placements yet, so a body that the file's assembly moves, turns or places
//! more than one time is refused by name. Before #6707 it was imported in
//! its own frame, one time, with no note. A body placed one time at the
//! identity, and a file with no assembly, import as before.
//! Provenance: our own files, made for this test with solidcraft-cli 0.62.0
//! (`run --in <design>.sc --out <file>.step`). The part is the box "Plate",
//! `solid.box` 40 x 30 x 10 mm at the origin. In `step_assembly/`:
//! `moved_20.step` links it one time with `component.insert_design` at
//! (0, 0, 20). `two_copies.step` links it two times, at x 0 and (`reuse`)
//! at x 60. `identity.step` links it one time at (0, 0, 0).
//! `component_moved_20.step` moves it into a new component
//! (`component.create`, `component.move_bodies`), then `occurrence.move` by
//! z 20. `turned.step` turns that component a quarter turn about Z
//! (`occurrence.move` with `axis` [0, 0, 1] and `angle` pi/2).
//! `two_root_bodies.step` holds the box "Part" and a second box "Stock" in
//! the design's root, with no assembly.
//!
//! Gate map (#6707): covers camcraft_kernel::solidcore_step (the placement
//! check of read_step and import_step).

use std::path::PathBuf;

use camcraft_kernel::solidcore_impl::SolidcoreKernel;
use camcraft_kernel::solidcore_step::{StepImport, import_step};
use solidcore::kernel::CancelToken;

#[path = "step_placement/assembly_paths.rs"]
mod assembly_paths;

fn fixture(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/models/step_assembly")
        .join(name);
    match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) => panic!("{}: {e}", path.display()),
    }
}

fn import(bytes: &[u8]) -> Result<StepImport, String> {
    import_step(&mut SolidcoreKernel::default(), bytes, &CancelToken::new())
        .map_err(|e| e.to_string())
}

#[track_caller]
fn refused(name: &str, bytes: &[u8], want: &[&str]) {
    match import(bytes) {
        Ok(i) => panic!(
            "{name}: imported {} solid(s) instead of refusing",
            i.solids.len()
        ),
        Err(msg) => {
            for w in want {
                assert!(msg.contains(w), "{name}: '{msg}' does not say '{w}'");
            }
        }
    }
}

#[test]
fn a_body_that_the_assembly_moves_or_turns_is_refused_by_name() {
    for name in ["moved_20.step", "component_moved_20.step"] {
        refused(
            name,
            &fixture(name),
            &[
                "'Plate' is placed by the file's assembly at another place (moved by 0.000, 0.000, \
                 20.000 mm): assembly placements are not imported yet",
            ],
        );
    }
    refused(
        "turned.step",
        &fixture("turned.step"),
        &[
            "'Plate' is placed by the file's assembly at another place",
            ", and turned): assembly placements are not imported yet",
        ],
    );
}

#[test]
fn a_body_placed_two_times_is_refused_by_name() {
    refused(
        "two_copies.step",
        &fixture("two_copies.step"),
        &["'Plate' is placed 2 times by the file's assembly: placed copies are not imported yet"],
    );
}

#[test]
fn a_body_placed_one_time_at_the_identity_imports_where_it_stands() {
    let i = match import(&fixture("identity.step")) {
        Ok(i) => i,
        Err(e) => panic!("identity.step: {e}"),
    };
    assert_eq!(i.solids.len(), 1);
    let m = &i.solids[0].measure;
    let want = [40.0, 30.0, 10.0];
    for a in 0..3 {
        assert!(m.min[a].abs() < 1e-6, "min {:?}, want the origin", m.min);
        assert!(
            (m.max[a] - want[a]).abs() < 1e-6,
            "max {:?}, want {want:?} mm",
            m.max
        );
    }
}

#[test]
fn a_file_with_no_assembly_imports_each_root_body() {
    let i = match import(&fixture("two_root_bodies.step")) {
        Ok(i) => i,
        Err(e) => panic!("two_root_bodies.step: {e}"),
    };
    let mut names: Vec<&str> = i.solids.iter().map(|s| s.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["Part", "Stock"]);
}

#[test]
fn an_assembly_structure_that_cannot_be_read_is_refused() {
    // The occurrence's shape representation names no relationship: the
    // product structure cannot be read, so no placement is proved.
    let text = String::from_utf8_lossy(&fixture("moved_20.step")).into_owned();
    let at = match text.find("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION(") {
        Some(at) => at + "CONTEXT_DEPENDENT_SHAPE_REPRESENTATION(".len(),
        None => panic!("moved_20.step has no CONTEXT_DEPENDENT_SHAPE_REPRESENTATION"),
    };
    let end = match text[at..].find(',') {
        Some(n) => at + n,
        None => {
            panic!("moved_20.step: the CONTEXT_DEPENDENT_SHAPE_REPRESENTATION has one parameter")
        }
    };
    let broken = format!("{}${}", &text[..at], &text[end..]);
    refused(
        "moved_20.step, no relationship",
        broken.as_bytes(),
        &[
            "the file's assembly structure cannot be read",
            "'Plate' is not proved",
        ],
    );
}
