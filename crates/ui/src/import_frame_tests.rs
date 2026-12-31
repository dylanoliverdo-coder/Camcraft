//! #6662: a model imported into a project with no model is framed. Before,
//! the camera stayed at the empty project's view: a part far from the
//! origin was listed under Models and drew nothing in the view, with no
//! message, and its eye changed nothing on the screen. A second model does
//! not move the camera.
//! Provenance: our own tests over our own state machine, an STL written
//! here and `short_units_metre.step` from testdata. No vendor material.
//!
//! Gate map (#6662): covers ui::state (state_import, finish_single_import)
//! and ui::state (frame_all) through the import handoff.

use std::path::{Path, PathBuf};

use camcraft_app::geometry::{Point3, cube};

use crate::state::{CommandKind, State};

/// The aspect of the view the tests look through (the harness's own).
const ASPECT: f64 = 1280.0 / 649.0;

fn testdata(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models").join(name)
}

/// An ASCII STL of the box `lo`..`hi`, written in a folder of its own.
fn box_stl(name: &str, lo: [f64; 3], hi: [f64; 3]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-6662-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let mesh = cube(Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2]));
    let mut text = format!("solid {name}\n");
    for t in mesh.facets.iter() {
        text.push_str("facet normal 0 0 0\nouter loop\n");
        for p in [t.a, t.b, t.c] {
            text.push_str(&format!("vertex {} {} {}\n", p.x, p.y, p.z));
        }
        text.push_str("endloop\nendfacet\n");
    }
    text.push_str(&format!("endsolid {name}\n"));
    let path = dir.join(format!("{name}.stl"));
    std::fs::write(&path, text).expect("write STL");
    path
}

/// A new project, as the New button makes it.
fn new_project() -> State {
    let mut state = State::new();
    state.pending.push_back(CommandKind::NewDocument);
    state.settle();
    state
}

fn import(state: &mut State, path: PathBuf) {
    state.pending.push_back(CommandKind::ImportFile(path));
    state.settle();
}

/// Of the drawn model vertices, how many there are and how many lie in the
/// view's clip volume, in front of the eye.
fn in_view(state: &State) -> (usize, usize) {
    let m = state.cam.mvp(ASPECT);
    let scene = crate::egui_app::world::collect(state);
    let mut out = (0, 0);
    for v in scene.parts.iter().filter(|p| !p.stock && !p.fill).flat_map(|p| p.verts.iter()) {
        let c: [f32; 4] = std::array::from_fn(|r| m[0][r] * v[0] + m[1][r] * v[1] + m[2][r] * v[2] + m[3][r]);
        out.0 += 1;
        if c[3] > 0.0 && c[0].abs() <= c[3] && c[1].abs() <= c[3] && c[2].abs() <= c[3] {
            out.1 += 1;
        }
    }
    out
}

/// The camera's pose, to compare: where it looks, from how far and how.
fn pose(state: &State) -> ([f64; 3], f64, f64, f64) {
    (state.cam.target, state.cam.dist, state.cam.yaw, state.cam.pitch)
}

#[test]
fn a_part_far_from_the_origin_is_framed_on_the_first_import() {
    let mut state = new_project();
    import(&mut state, box_stl("far", [5000.0, 3000.0, 0.0], [5060.0, 3040.0, 20.0]));
    assert!(state.status.starts_with("imported far"), "{}", state.status);
    let (all, seen) = in_view(&state);
    assert_eq!(all, 36, "the part is drawn");
    assert_eq!(seen, all, "every vertex of the part is in the view");
}

#[test]
fn a_part_larger_than_the_empty_view_is_framed_on_the_first_import() {
    let mut state = new_project();
    // A one-metre cube: the empty project's eye stands inside it.
    import(&mut state, testdata("short_units_metre.step"));
    assert!(state.status.starts_with("imported short_units_metre"), "{}", state.status);
    let (all, seen) = in_view(&state);
    assert!(all > 0, "the part is drawn");
    assert_eq!(seen, all, "every vertex of the part is in the view, the eye outside it");
}

#[test]
fn a_second_part_does_not_move_the_camera() {
    let mut state = new_project();
    import(&mut state, box_stl("near", [0.0, 0.0, 0.0], [40.0, 30.0, 10.0]));
    let framed = pose(&state);
    import(&mut state, box_stl("other", [5000.0, 3000.0, 0.0], [5060.0, 3040.0, 20.0]));
    assert!(state.status.starts_with("imported other"), "{}", state.status);
    assert_eq!(pose(&state), framed, "the camera stays where the user has it");
}

#[test]
fn a_refused_import_leaves_the_empty_view() {
    let mut state = new_project();
    let before = pose(&state);
    import(&mut state, testdata("tool_csys_none.step"));
    assert!(state.status.starts_with("import refused"), "{}", state.status);
    assert_eq!(pose(&state), before, "nothing landed, nothing is framed");
}

#[test]
fn a_project_with_stock_and_no_model_frames_its_first_model() {
    use camcraft_app::commands::SetStock;
    use camcraft_app::schema::Location;
    use camcraft_app::stock::StockShape;
    let mut state = new_project();
    let stock = SetStock::new(&state.world, StockShape::Box { dx: 80.0, dy: 60.0, dz: 30.0 }, Location::default())
        .expect("box stock");
    state.history.execute(&state.world, stock);
    import(&mut state, box_stl("far_of_stock", [600.0, 400.0, 0.0], [660.0, 440.0, 20.0]));
    assert!(state.status.starts_with("imported far_of_stock"), "{}", state.status);
    let (all, seen) = in_view(&state);
    assert_eq!((all, seen), (36, 36), "the stock is no model: the first model is framed");
}
