//! #5318: the start offset of the automatic tabs over MCP - the params
//! patch sets it through the undoable edit, a bad length is refused by
//! name and changes nothing, the project file keeps it, and the posted
//! cut moves while the count of stretches stays.

use super::*;

fn auto_tabs() -> Value {
    json!({ "tabs": { "width": 2.0, "auto": { "count": 4 } } })
}

fn post(c: &mut Client, dir: &Path, name: &str) -> String {
    let out = dir.join(name);
    c.ok("post", json!({ "post": POST, "output": out }));
    std::fs::read_to_string(&out).expect("posted file")
}

#[test]
fn plasma_mcp_sets_the_tab_start_offset_undoably_and_the_posted_cut_moves() {
    let dir = tmp_dir("tabs-offset");
    let mut c = plasma_job(&dir);
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": auto_tabs() }));
    let four = c.params();
    assert!(four["tabs"].get("start_offset").is_none(), "no offset writes no key: {four}");
    c.ok("generate", json!({ "name": "Plasma1" }));
    let before = post(&mut c, &dir, "before.nc");
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": { "tabs": { "start_offset": 7.5 } } }));
    assert_eq!(c.params()["tabs"]["start_offset"], json!(7.5), "{}", c.params());
    c.ok("undo", json!({}));
    assert_eq!(c.params(), four, "one undo step clears the offset");
    c.ok("redo", json!({}));
    let generated = c.ok("generate", json!({ "name": "Plasma1" }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    assert!(generated.to_string().contains("4 tab(s)"), "the count stays: {generated}");
    let verified = c.ok("verify", json!({}));
    assert_eq!(verified["ok"], json!(true), "{verified}");
    let file = dir.join("offset.camproj");
    c.ok("save_project", json!({ "path": file }));
    let mut d = Client::new();
    d.ok("open_project", json!({ "path": file }));
    assert_eq!(d.params(), c.params(), "the offset round-trips the project file");
    let after = post(&mut d, &dir, "after.nc");
    assert_ne!(before, after, "the offset moves the posted cut");
    let lit = |nc: &str| nc.lines().filter(|line| *line == "M200").count();
    assert_eq!((lit(&before), lit(&after)), (5, 5), "the hole once, the outline once per stretch between its 4 tabs");
    // A bad length: refused by name, nothing changes.
    let job = c.ok("get_job", json!({}));
    for bad in [json!(-1.0), json!(1.0e9)] {
        let why = c.refused("edit_operation", json!({ "name": "Plasma1", "params": { "tabs": { "start_offset": bad } } }));
        assert!(why.contains("automatic tab start offset must be 0 to"), "{bad}: {why}");
    }
    let manual = json!({ "tabs": { "count": 1, "width": 2.0, "at": [[0.0, 20.0]], "auto": null } });
    let why = c.refused("edit_operation", json!({ "name": "Plasma1", "params": manual }));
    assert!(why.contains("no contour asks for automatic tabs"), "an offset with nothing to move: {why}");
    assert_eq!(c.ok("get_job", json!({})), job, "a refused edit changes nothing");
    // Back to 0 by the patch: the key goes and the cut is the one of before.
    c.ok("edit_operation", json!({ "name": "Plasma1", "params": { "tabs": { "start_offset": 0.0 } } }));
    assert_eq!(c.params(), four, "{}", c.params());
    c.ok("generate", json!({ "name": "Plasma1" }));
    assert_eq!(post(&mut c, &dir, "zero.nc"), before, "an offset of 0 posts the cut of before");
    std::fs::remove_dir_all(dir).expect("clean temporary files");
}
