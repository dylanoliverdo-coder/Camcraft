//! A look changes nothing: every group of an operation page, the Advanced rows
//! too, is drawn over an operation, and the document is the same text after it.
//! The kinds one by one, each as the ribbon makes it, and (ignored, evidence)
//! every operation of the example projects. Each line that starts with LOOK has
//! a digest of the operation and of the document, to compare two builds.
//! Provenance: our own page law; no vendor material.

use std::hash::{Hash, Hasher};

use camcraft_app::commands::AddTool;
use camcraft_app::operation::{KindInfo, tool_gate};
use camcraft_app::project::{load_document_text, save_text};

use super::super::*;
use crate::state::State;

type H = Harness<'static, ShellUi>;

fn digest(text: &str) -> String {
    let mut h = std::hash::DefaultHasher::new();
    text.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn operations(s: &State) -> Vec<String> {
    let mut names: Vec<String> = model::named_entities(&s.world).into_iter().filter(|(_, e)| model::operation_of(&s.world, e).is_some()).map(|(n, _)| n).collect();
    names.sort();
    names
}

fn params(s: &State, name: &str) -> String {
    let op = model::find_by_name(&s.world, name).and_then(|e| model::operation_of(&s.world, &e)).expect("the operation");
    format!("{} {:?} {:?} {:?} {:?}", op.tool, op.spindle_rpm, op.coolant, op.area, op.params)
}

/// Every group of the page of `name`, one after the other. Gives what changed.
fn look(h: &mut H, name: &str) -> Vec<String> {
    let text = |h: &H| save_text(&h.state().state.world).expect("saved");
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation(name.into()));
    crate::egui_app::op_page::advanced::open_all(&h.ctx);
    h.run_steps(2);
    let (was, doc) = (params(&h.state().state, name), text(h));
    let mut changed = Vec::new();
    for sec in 0..=crate::egui_app::op_tabs::SEC_ACCURACY {
        let s = &mut h.state_mut().state;
        s.op_groups.show_only(s.op_ui.params.kind(), sec);
        s.op_tab = sec;
        h.run_steps(3);
        let s = &h.state().state;
        if s.has_page_edits() {
            changed.push(format!("{name}, section {sec}: the page holds an edit"));
        }
        if params(s, name) != was || text(h) != doc {
            changed.push(format!("{name}, section {sec}: the document changed"));
        }
    }
    println!("LOOK {name} | {} | {}", digest(&was), digest(&doc));
    changed
}

#[test]
fn a_look_at_the_page_of_a_new_operation_changes_nothing() {
    let mut changed = Vec::new();
    let mut made = 0;
    for (i, info) in KindInfo::ALL.iter().enumerate() {
        let mut h = shell_harness();
        h.run_steps(1);
        let s = &mut h.state_mut().state;
        s.machines_pane.user_dir = Some(None);
        for (n, t) in camcraft_app::tools::catalog() {
            if tool_gate::fitting_tools(&s.world, info).is_empty()
                && let Ok(add) = AddTool::new(&s.world, n, t)
            {
                s.history.execute(&s.world, add);
                if tool_gate::fitting_tools(&s.world, info).is_empty() {
                    s.pending.push_back(CommandKind::Undo);
                    s.drain_actions();
                }
            }
        }
        let before = operations(s);
        crate::actions::add_operation(s, i);
        s.drain_actions();
        h.run_steps(2);
        let Some(name) = operations(&h.state().state).into_iter().find(|n| !before.contains(n)) else {
            println!("LOOK {} is not made here: {}", info.label, h.state().state.status);
            continue;
        };
        made += 1;
        changed.extend(look(&mut h, &name));
    }
    assert!(changed.is_empty(), "{changed:#?}");
    assert!(made >= 20, "{made} kinds are made on the seed job");
}

#[test]
#[ignore = "evidence: every operation of the example projects"]
fn a_look_at_the_example_projects_changes_nothing() {
    fn projects(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).expect("a folder").flatten() {
            let p = e.path();
            if p.is_dir() {
                projects(&p, out);
            } else if p.extension().is_some_and(|x| x == "camproj") {
                out.push(p);
            }
        }
    }
    let mut files = Vec::new();
    projects(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"), &mut files);
    files.sort();
    let mut changed = Vec::new();
    for file in &files {
        let loaded = load_document_text(&std::fs::read_to_string(file).expect("a project")).expect("it loads");
        let mut h = shell_harness();
        h.run_steps(1);
        let s = &mut h.state_mut().state;
        s.machines_pane.user_dir = Some(None);
        s.adopt_loaded_document(loaded);
        h.run_steps(2);
        println!("LOOK file {}", file.file_name().unwrap_or_default().to_string_lossy());
        for name in operations(&h.state().state) {
            changed.extend(look(&mut h, &name));
        }
    }
    assert!(changed.is_empty(), "{changed:#?}");
}
