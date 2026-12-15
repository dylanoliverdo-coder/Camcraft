//! #5482: a headless project open succeeds when the load set the project
//! path, even after the link check replaces the "opened " status with the
//! update line of a changed linked file. A project that does not load is
//! still a failure that names the file.
//!
//! Gate map (M4.4): covers ui::headless_open.
//! Provenance: our own tests.

use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

use camcraft_app::{model, project};

use crate::state::{CommandKind, State};

use super::open;

/// An ASCII STL of a box from the origin to (`dx`, `dy`, `dz`).
fn box_stl(dx: f64, dy: f64, dz: f64) -> String {
    let p = |x: f64, y: f64, z: f64| [x * dx, y * dy, z * dz];
    let quads = [
        ([0.0, 0.0, -1.0], [p(0., 0., 0.), p(0., 1., 0.), p(1., 1., 0.), p(1., 0., 0.)]),
        ([0.0, 0.0, 1.0], [p(0., 0., 1.), p(1., 0., 1.), p(1., 1., 1.), p(0., 1., 1.)]),
        ([0.0, -1.0, 0.0], [p(0., 0., 0.), p(1., 0., 0.), p(1., 0., 1.), p(0., 0., 1.)]),
        ([0.0, 1.0, 0.0], [p(0., 1., 0.), p(0., 1., 1.), p(1., 1., 1.), p(1., 1., 0.)]),
        ([-1.0, 0.0, 0.0], [p(0., 0., 0.), p(0., 0., 1.), p(0., 1., 1.), p(0., 1., 0.)]),
        ([1.0, 0.0, 0.0], [p(1., 0., 0.), p(1., 1., 0.), p(1., 1., 1.), p(1., 0., 1.)]),
    ];
    let mut out = String::from("solid box\n");
    for (n, q) in quads {
        for tri in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            out.push_str(&format!(" facet normal {} {} {}\n  outer loop\n", n[0], n[1], n[2]));
            for v in tri {
                out.push_str(&format!("   vertex {} {} {}\n", v[0], v[1], v[2]));
            }
            out.push_str("  endloop\n endfacet\n");
        }
    }
    out.push_str("endsolid box\n");
    out
}

/// A folder that holds `box.stl` and the project that links it.
struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("camcraft-ui-5482-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        Dir(dir)
    }

    fn stl(&self) -> PathBuf {
        self.0.join("box.stl")
    }

    fn project(&self) -> PathBuf {
        self.0.join("linked.camproj")
    }

    fn write_stl(&self, dz: f64, tick: u64) {
        std::fs::write(self.stl(), box_stl(10.0, 10.0, dz)).expect("write stl");
        std::fs::File::options()
            .write(true)
            .open(self.stl())
            .expect("open stl")
            .set_modified(UNIX_EPOCH + Duration::from_secs(1_700_000_000 + tick * 2))
            .expect("stamp stl");
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Import `box.stl` and save the project that links it.
fn saved(dir: &Dir) {
    let mut state = State::new();
    state.pending.push_back(CommandKind::ImportFile(dir.stl()));
    state.settle();
    assert!(model::find_by_name(&state.world, "box").is_some(), "{}", state.status);
    project::save(&state.world, &dir.project()).expect("save project");
}

fn top_z(state: &State) -> f64 {
    let (_, e) = model::model_entities(&state.world)
        .into_iter()
        .find(|(_, e)| !model::is_stock(&state.world, e))
        .expect("the linked model");
    let facets = model::facets_of(&state.world, &e).expect("facets");
    facets.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::MIN, f64::max)
}

#[test]
fn a_changed_linked_file_still_counts_as_an_open_project() {
    let dir = Dir::new("changed");
    dir.write_stl(5.0, 1);
    saved(&dir);
    dir.write_stl(8.0, 2);

    let opened = open(CommandKind::OpenProjectFile(dir.project())).expect("the project opened");
    assert_eq!(opened.state.project_path.as_deref(), Some(dir.project().as_path()));
    // The old check required a status that starts with "opened ". The link
    // update replaces that line after a successful load.
    assert!(
        !opened.state.status.starts_with("opened "),
        "the link update replaced the open line: {}",
        opened.state.status
    );
    assert!(opened.state.status.starts_with("updated box"), "{}", opened.state.status);
    assert!((top_z(&opened.state) - 8.0).abs() < 1e-6, "the changed file was imported: {}", opened.state.status);
    assert!(opened.has_geometry);
    assert!(opened.said.starts_with("opened linked.camproj:"), "{}", opened.said);
}

#[test]
fn an_unchanged_linked_file_still_opens() {
    let dir = Dir::new("same");
    dir.write_stl(5.0, 1);
    saved(&dir);

    let opened = open(CommandKind::OpenProjectFile(dir.project())).expect("the project opened");
    assert_eq!(opened.state.project_path.as_deref(), Some(dir.project().as_path()));
    assert!(opened.state.status.starts_with("opened "), "{}", opened.state.status);
    assert!((top_z(&opened.state) - 5.0).abs() < 1e-6, "{}", opened.state.status);
}

#[test]
fn a_missing_project_is_still_a_failed_open() {
    let missing = std::env::temp_dir().join(format!("camcraft-ui-5482-missing-{}-nope.camproj", std::process::id()));
    match open(CommandKind::OpenProjectFile(missing)) {
        Err(err) => {
            assert!(err.contains("did not open"), "{err}");
            assert!(err.contains("open failed"), "{err}");
        }
        Ok(_) => panic!("a missing project does not open"),
    }
}
