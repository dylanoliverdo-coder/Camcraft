//! #3691: a save into another folder keeps each relative model link on the
//! same file. The link is written again relative to the new folder as one
//! undo step and records that folder, so an undo, a redo and a live MCP
//! save read the same file whatever folder the window holds. A symlink in
//! the link keeps its meaning. Absolute links and a save into the same
//! folder change nothing; a failed save leaves the links and the whole
//! history (its redo steps too) as they were. The script and MCP save
//! doors obey the same law.
//! Provenance: our own fixtures over our own commands.
//!
//! Gate map (#3691): covers app::commands::model_link_rebase,
//! app::model_source (resolve), app::project (save), app::script::api
//! (v_save), app::mcp::tools (save_project), app::mcp::live.

use std::path::{Path, PathBuf};

use flecs_ecs::prelude::World;
use serde_json::{json, Value};

use camcraft_app::commands::model_link_rebase::{link_from, save_rebased};
use camcraft_app::commands::{History, ImportModel, RebaseModelLinks, SetModelSource};
use camcraft_app::mcp::{answer_live_with, LiveGate, LiveOptions, Server};
use camcraft_app::schema::ModelSource;
use camcraft_app::world::new_world;
use camcraft_app::{model, model_source, project};

use super::{source_of, testdata};

/// A temporary root with `old/parts/part.stl` (a copy of `cube.stl`) and an
/// empty `new/` folder.
struct Root(PathBuf);

impl Root {
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!("camcraft-3691-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("old/parts")).expect("old/parts");
        std::fs::create_dir_all(root.join("new")).expect("new");
        std::fs::copy(testdata("cube.stl"), root.join("old/parts/part.stl")).expect("copy cube");
        Root(root)
    }
    fn at(&self, rel: &str) -> PathBuf {
        self.0.join(rel)
    }
    /// The linked file, as the file system names it.
    fn part(&self) -> PathBuf {
        std::fs::canonicalize(self.at("old/parts/part.stl")).expect("the part file")
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The model `part` imported, its link made relative to `old/`.
fn linked_relative(root: &Root) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::new(&root.at("old/parts/part.stl")).expect("import"));
    let e = model::find_by_name(&world, "part").expect("part");
    let src = model_source::of(&world, &e).expect("linked");
    model_source::set(&world, &e, Some(&ModelSource { path: "parts/part.stl".into(), ..src }));
    h.mark_clean();
    (world, h)
}

/// The file the link of `part` names, read as a window that holds the
/// project file `project` reads it (`None`: no such file).
fn names(world: &World, project: &Path) -> Option<PathBuf> {
    let src = source_of(world, "part")?;
    std::fs::canonicalize(model_source::resolve(&src, Some(project))).ok()
}

fn link_text(world: &World) -> Option<String> {
    source_of(world, "part").map(|s| s.path)
}

#[test]
fn the_link_text_from_a_folder_is_relative_with_slashes() {
    let root = Root::new("paths");
    std::fs::create_dir_all(root.at("a/b/c")).expect("a/b/c");
    assert_eq!(link_from(&root.at("old"), &root.at("old/parts/part.stl")), "parts/part.stl");
    assert_eq!(link_from(&root.at("new"), &root.at("old/parts/part.stl")), "../old/parts/part.stl");
    assert_eq!(link_from(&root.at("a/b/c"), &root.at("old/parts/part.stl")), "../../../old/parts/part.stl");
    assert_eq!(link_from(&root.at("new"), &root.at("old/./parts/../parts/part.stl")), "../old/parts/part.stl", "dots are read through the file system");
    let missing = root.at("old/parts/gone.stl");
    assert_eq!(Path::new(&link_from(&root.at("new"), &missing)), missing.as_path(), "a missing file keeps its absolute path");
}

#[test]
fn a_save_into_another_folder_rewrites_the_relative_link_as_one_undo_step() {
    let root = Root::new("save");
    let (world, mut h) = linked_relative(&root);
    let sha = source_of(&world, "part").expect("linked").sha256;
    let (from, to) = (root.at("old/job.camproj"), root.at("new/job.camproj"));
    let (saved, count) = save_rebased(&world, &mut h, Some(&from), &to, |w| project::save(w, &to));
    saved.expect("saved");
    assert_eq!(count, 1);
    let now = source_of(&world, "part").expect("still linked");
    assert_eq!(now.path, "../old/parts/part.stl");
    assert_eq!(now.sha256, sha, "the digest does not change");
    assert_eq!(names(&world, &to), Some(root.part()), "the link reads the same file from the new folder");
    // The saved file has the new text, read against its own folder.
    let reopened = new_world();
    project::load(&reopened, &to).expect("load");
    assert_eq!(link_text(&reopened).as_deref(), Some("../old/parts/part.stl"));
    assert_eq!(names(&reopened, &to), Some(root.part()));
    // One undo step puts the old text back.
    assert!(h.undo(&world));
    assert_eq!(link_text(&world).as_deref(), Some("parts/part.stl"));
}

#[test]
fn undo_and_redo_after_a_save_as_keep_the_link_on_its_file() {
    let root = Root::new("undo");
    let (world, mut h) = linked_relative(&root);
    let (from, to) = (root.at("old/job.camproj"), root.at("new/job.camproj"));
    save_rebased(&world, &mut h, Some(&from), &to, |w| project::save(w, &to)).0.expect("saved");
    // The window now holds `to`; the old text must still name the file.
    assert!(h.undo(&world));
    assert_eq!(link_text(&world).as_deref(), Some("parts/part.stl"));
    assert_eq!(names(&world, &to), Some(root.part()), "undo: the old text is read against its old folder");
    assert!(h.redo(&world));
    assert_eq!(link_text(&world).as_deref(), Some("../old/parts/part.stl"));
    assert_eq!(names(&world, &to), Some(root.part()), "redo");
    assert_eq!(names(&world, &from), Some(root.part()), "a window at the old file reads the same file");
    // A save after the undo goes from the link's own folder.
    assert!(h.undo(&world));
    let back = root.at("old/again.camproj");
    save_rebased(&world, &mut h, Some(&to), &back, |w| project::save(w, &back)).0.expect("saved again");
    let reopened = new_world();
    project::load(&reopened, &back).expect("load");
    assert_eq!(link_text(&reopened).as_deref(), Some("parts/part.stl"));
    assert_eq!(names(&reopened, &back), Some(root.part()));
}

#[test]
fn absolute_links_the_same_folder_and_a_new_project_change_nothing() {
    let root = Root::new("same");
    let (world, _) = linked_relative(&root);
    assert!(RebaseModelLinks::new(&world, Some(&root.at("old/a.camproj")), &root.at("old/b.camproj")).is_none(), "same folder");
    assert!(RebaseModelLinks::new(&world, None, &root.at("new/a.camproj")).is_none(), "a project not saved before");
    let e = model::find_by_name(&world, "part").expect("part");
    let abs = root.at("old/parts/part.stl").to_string_lossy().into_owned();
    let src = model_source::of(&world, &e).expect("linked");
    model_source::set(&world, &e, Some(&ModelSource { path: abs, ..src }));
    assert!(RebaseModelLinks::new(&world, Some(&root.at("old/a.camproj")), &root.at("new/a.camproj")).is_none(), "an absolute link");
}

#[test]
fn a_failed_save_leaves_the_link_and_the_history_as_they_were() {
    let root = Root::new("fail");
    let (world, mut h) = linked_relative(&root);
    let (from, to) = (root.at("old/job.camproj"), root.at("missing/job.camproj"));
    let done = h.done_len();
    // An empty redo stack stays empty.
    let (saved, count) = save_rebased(&world, &mut h, Some(&from), &to, |w| project::save(w, &to));
    assert!(saved.is_err(), "a save into a missing folder fails");
    assert_eq!(count, 0, "no link was rewritten");
    assert_eq!(link_text(&world).as_deref(), Some("parts/part.stl"), "the link is back");
    assert!(!h.is_dirty(), "the history is at the saved point");
    assert_eq!(h.done_len(), done, "no step was added");
    assert!(!h.can_redo(), "a failed save makes no redo step");
    // A pending redo step stays and still redoes.
    h.execute(&world, SetModelSource::unlink(&world, "part").expect("unlink"));
    assert!(h.undo(&world));
    assert!(h.can_redo());
    let (saved, _) = save_rebased(&world, &mut h, Some(&from), &to, |w| project::save(w, &to));
    assert!(saved.is_err());
    assert_eq!(h.done_len(), done);
    assert!(h.redo(&world), "the pending unlink is kept");
    assert_eq!(source_of(&world, "part"), None, "and it redoes");
}

#[test]
fn a_live_mcp_save_as_keeps_the_window_link_on_its_file() {
    let root = Root::new("live");
    let (world, mut h) = linked_relative(&root);
    let from = root.at("old/job.camproj");
    project::save(&world, &from).expect("save the relative project");
    std::fs::create_dir_all(root.at("new/nested")).expect("new/nested");
    let to = root.at("new/nested/job.camproj");
    let args = json!({ "path": to });
    let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "save_project", "arguments": args } }).to_string();
    let options = LiveOptions { gate: LiveGate::allow_once("save_project", args.clone()), ..LiveOptions::default() };
    // The window holds `from` and keeps it: the live bridge saves a copy.
    let answer = answer_live_with(&world, &mut h, Some(&from), &line, &options);
    let reply: Value = serde_json::from_str(answer.reply.as_deref().unwrap_or("{}")).expect("a reply");
    assert!(reply["result"]["isError"] != json!(true), "{reply}");
    assert!(to.is_file(), "the copy is written");
    assert_eq!(link_text(&world).as_deref(), Some("../../old/parts/part.stl"));
    assert_eq!(names(&world, &from), Some(root.part()), "the window at its old file reads the same file");
    let copy = new_world();
    project::load(&copy, &to).expect("load the copy");
    assert_eq!(names(&copy, &to), Some(root.part()), "the copy reads it from its own folder");
    assert!(h.undo(&world), "the window's Ctrl+Z undoes the agent's rewrite");
    assert_eq!(names(&world, &from), Some(root.part()));
}

/// The text `old/alias/../part.stl` with `old/alias -> other/deep` names
/// `other/part.stl` on disk. Folding the `..` first would name
/// `old/part.stl`, which is not there.
#[cfg(unix)]
#[test]
fn a_symlink_in_the_link_keeps_its_meaning() {
    let root = Root::new("symlink");
    std::fs::create_dir_all(root.at("other/deep")).expect("other/deep");
    std::fs::copy(testdata("cube.stl"), root.at("other/part.stl")).expect("copy cube");
    std::os::unix::fs::symlink(root.at("other/deep"), root.at("old/alias")).expect("symlink");
    let file = std::fs::canonicalize(root.at("other/part.stl")).expect("other/part.stl");
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::new(&root.at("other/part.stl")).expect("import"));
    let e = model::find_by_name(&world, "part").expect("part");
    let src = model_source::of(&world, &e).expect("linked");
    model_source::set(&world, &e, Some(&ModelSource { path: "alias/../part.stl".into(), ..src }));
    let (from, to) = (root.at("old/job.camproj"), root.at("new/job.camproj"));
    assert_eq!(names(&world, &from), Some(file.clone()), "the fixture reads other/part.stl");
    save_rebased(&world, &mut h, Some(&from), &to, |w| project::save(w, &to)).0.expect("saved");
    assert_eq!(link_text(&world).as_deref(), Some("../other/part.stl"));
    assert_eq!(names(&world, &to), Some(file.clone()));
    let reopened = new_world();
    project::load(&reopened, &to).expect("load");
    assert_eq!(names(&reopened, &to), Some(file));
}

fn call(server: &mut Server, id: i64, name: &str, args: Value) -> Value {
    let reply = server
        .handle(&json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } }))
        .expect("a request gets a response");
    let result = &reply["result"];
    assert!(result["isError"] != json!(true), "{name} refused: {reply}");
    result["structuredContent"].clone()
}

fn mcp_link(server: &mut Server, id: i64) -> Option<String> {
    let job = call(server, id, "get_job", json!({}));
    job["models"].as_array()?.iter().find(|m| m["name"] == json!("part"))?["source"]["path"].as_str().map(str::to_owned)
}

#[test]
fn the_mcp_save_into_another_folder_rewrites_the_relative_link_too() {
    let root = Root::new("mcp");
    let (world, _) = linked_relative(&root);
    let from = root.at("old/job.camproj");
    project::save(&world, &from).expect("save the relative project");
    let mut server = Server::new();
    call(&mut server, 1, "open_project", json!({ "path": from }));
    assert_eq!(mcp_link(&mut server, 2).as_deref(), Some("parts/part.stl"));
    let to = root.at("new/job.camproj");
    call(&mut server, 3, "save_project", json!({ "path": to }));
    assert_eq!(mcp_link(&mut server, 4).as_deref(), Some("../old/parts/part.stl"));
    call(&mut server, 5, "undo", json!({}));
    assert_eq!(mcp_link(&mut server, 6).as_deref(), Some("parts/part.stl"), "one undo step");
}
