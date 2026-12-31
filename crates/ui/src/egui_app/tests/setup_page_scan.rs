//! No file but the ones of the subject sets the page or the picks.
//! Provenance: our own tests; no vendor material.

/// Only `state_subject.rs` sets the page or the picks. The fields are private to the
/// window's build; this covers the files that are children of `state` too.
#[test]
fn one_file_sets_the_page_and_the_picks() {
    fn walk(dir: &std::path::Path, out: &mut Vec<String>) {
        for f in std::fs::read_dir(dir).expect("the sources").flatten() {
            let path = f.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if path.is_dir() {
                if name != "tests" {
                    walk(&path, out);
                }
                continue;
            }
            if !name.ends_with(".rs") || name.ends_with("tests.rs") || ["state_subject.rs", "state_selection.rs", "state_thing.rs"].contains(&name.as_str()) {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("a source");
            let text = text.split("#[cfg(test)]\nmod ").next().unwrap_or_default();
            for (n, line) in text.lines().enumerate() {
                let sets = ["ui_target = ", "&mut self.selection", "self.select(", "state.select(", "CommandKind::Select(", "selection.clear()", "selection.retain_live("].iter().any(|w| line.contains(w));
                if sets && !line.trim_start().starts_with("//") {
                    out.push(format!("{name}:{}: {}", n + 1, line.trim()));
                }
            }
        }
    }
    let mut found = Vec::new();
    walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
    // The click on a body in the view, its undo, the queue that runs it, and one fixture of tests.
    let known = [("interact.rs", "CommandKind::Select(hit)"), ("selection_undo.rs", "self.select(mem."), ("state.rs", "CommandKind::Select(name) =>"), ("radial_view_fixture.rs", "")];
    found.retain(|l| !known.iter().any(|(file, what)| l.starts_with(&format!("{file}:")) && l.contains(what)));
    assert!(found.is_empty(), "set the page and the picks with `State::show` or `State::land_on`:\n{}", found.join("\n"));
}
