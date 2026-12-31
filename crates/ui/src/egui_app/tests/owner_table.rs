//! #9962, the owner rule as a table: every window, dialog or editor of the program that holds a
//! setup, against the five things that change the setups under it (the Setup click from an unnamed
//! document, its undo, its redo, another setup made active, the delete of its setup). For each:
//! who does its button act on? A holder that is not in this table fails the guard, as
//! `view_menu/library_guard.rs` does for the Library menu.
//! Gate map: covers ui::state_first_setup, ui::egui_app::panes::library_menu, ui::state_documents_shared.
//! Provenance: our own tests over our own shell; no vendor material.

use camcraft_app::setup;

use super::*;
use crate::state::CommandKind;

/// The holders: a name, how it opens for a setup, and what setup it names now (`None`: closed).
struct Holder {
    name: &'static str,
    open: fn(&mut State, &str),
    owner: fn(&State) -> Option<String>,
    /// The editor keeps its draft when its setup is gone (its Apply refuses by name).
    keeps_draft: bool,
}

fn dialog(st: &State) -> Option<String> {
    st.fixture_lib.as_ref().map(|d| d.setup().to_owned())
}

fn holders() -> Vec<Holder> {
    use crate::state::FixtureLibDialog as D;
    fn h(name: &'static str, open: fn(&mut State, &str), owner: fn(&State) -> Option<String>) -> Holder {
        Holder { name, open, owner, keeps_draft: false }
    }
    vec![
        h("Machines window", |s, n| s.open_machines_window(n), |s| s.machines_pane.window.clone()),
        h("Post process window", |s, n| s.open_post_window(n), |s| s.post_window.clone()),
        Holder {
            name: "Machine editor",
            // The editor opens for the active setup (`None` when the document names none).
            open: |s, _| {
                s.run(CommandKind::LoadBuiltinMachine("Doosan DNM 5700".into()));
                s.run(CommandKind::EditMachineDialog);
            },
            owner: |s| s.machine_editor.as_ref().map(|e| e.setup.clone().unwrap_or_default()),
            keeps_draft: true,
        },
        h("Fixtures: Save", |s, n| s.open_fixture_library_save(n.into()), |s| dialog(s).filter(|_| matches!(s.fixture_lib, Some(D::Save(_))))),
        h("Fixtures: Insert", |s, n| s.open_fixture_library_insert(n.into()), |s| dialog(s).filter(|_| matches!(s.fixture_lib, Some(D::Insert(_))))),
        h("Fixtures: Vise", |s, n| s.open_vise_dialog(n.into()), |s| dialog(s).filter(|_| matches!(s.fixture_lib, Some(D::Vise(_))))),
        h("Fixtures: Plate", |s, n| s.open_plate_dialog(n.into()), |s| dialog(s).filter(|_| matches!(s.fixture_lib, Some(D::Plate(_))))),
        h("Fixtures: Accessory", |s, n| s.open_accessory_dialog(n.into()), |s| dialog(s).filter(|_| matches!(s.fixture_lib, Some(D::Accessory(_))))),
        h("Fixtures: Profile", |s, n| s.open_profile_fixture_dialog(n.into()), |s| dialog(s).filter(|_| matches!(s.fixture_lib, Some(D::Profile(_))))),
    ]
}

fn shell() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    h.run_steps(3);
    h
}

fn frames(h: &mut Harness<'static, ShellUi>) {
    h.run_steps(3);
}

fn owner(h: &Harness<'static, ShellUi>, holder: &Holder) -> Option<String> {
    (holder.owner)(&h.state().state)
}

#[test]
fn the_setup_click_gives_each_holder_of_the_unnamed_setup_to_setup1() {
    for holder in holders() {
        let mut h = shell();
        (holder.open)(&mut h.state_mut().state, "");
        assert_eq!(owner(&h, &holder).as_deref(), Some(""), "{}: the input state: opened for the unnamed setup", holder.name);
        panes::run_cmd(panes::Cmd::Setups, &mut h.state_mut().state);
        frames(&mut h);
        assert_eq!(setup::active(&h.state().state.world).as_deref(), Some("Setup2"), "{}: the input state", holder.name);
        assert_eq!(owner(&h, &holder).as_deref(), Some("Setup1"), "{}: it belongs to Setup1, not to the active Setup2", holder.name);
        // Undo takes both setups away: the owner is gone.
        crate::actions::undo(&mut h.state_mut().state);
        frames(&mut h);
        assert!(setup::names(&h.state().state.world).is_empty(), "{}: the input state: both setups gone", holder.name);
        let left = owner(&h, &holder);
        if holder.keeps_draft {
            assert_eq!(left.as_deref(), Some("Setup1"), "{}: the draft stays, its Apply refuses by name", holder.name);
        } else {
            assert_eq!(left, None, "{}: closed with a word", holder.name);
            assert!(h.state().state.status.contains("Setup1"), "{}: {}", holder.name, *h.state().state.status);
        }
    }
}

#[test]
fn a_redo_gives_each_holder_of_the_unnamed_setup_to_setup1() {
    for holder in holders() {
        let mut h = shell();
        // The editor opens by a history step of its own (the machine), which would end the redo:
        // it opens first, and the redo must leave it with Setup1.
        if holder.keeps_draft {
            (holder.open)(&mut h.state_mut().state, "");
        }
        panes::run_cmd(panes::Cmd::Setups, &mut h.state_mut().state);
        crate::actions::undo(&mut h.state_mut().state);
        frames(&mut h);
        if !holder.keeps_draft {
            (holder.open)(&mut h.state_mut().state, "");
        }
        crate::actions::redo(&mut h.state_mut().state);
        frames(&mut h);
        assert_eq!(setup::names(&h.state().state.world), ["Setup1", "Setup2"], "{}: the input state", holder.name);
        assert_eq!(owner(&h, &holder).as_deref(), Some("Setup1"), "{}", holder.name);
    }
}

#[test]
fn another_active_setup_or_a_delete_does_not_move_a_holder() {
    for holder in holders() {
        let mut h = shell();
        let st = &mut h.state_mut().state;
        st.run(CommandKind::AddSetup { carry: false });
        assert_eq!(setup::names(&st.world), ["Setup1", "Setup2"], "{}: the input state", holder.name);
        let named = setup::active(&st.world).unwrap_or_default();
        (holder.open)(st, &named);
        assert_eq!(owner(&h, &holder).as_deref(), Some(named.as_str()), "{}: the input state", holder.name);
        h.state_mut().state.run(CommandKind::ActivateSetup(Some("Setup1".into())));
        frames(&mut h);
        assert_eq!(owner(&h, &holder).as_deref(), Some(named.as_str()), "{}: another setup is active, the owner stays", holder.name);
        h.state_mut().state.delete_setup_named(&named);
        frames(&mut h);
        assert!(!setup::names(&h.state().state.world).contains(&named), "{}: the input state: deleted", holder.name);
        let left = owner(&h, &holder);
        if holder.keeps_draft {
            assert_eq!(left.as_deref(), Some(named.as_str()), "{}: the draft stays, its Apply refuses by name", holder.name);
        } else {
            assert_eq!(left, None, "{}: closed with a word", holder.name);
        }
    }
}

/// The guard: every `pub setup` field of a struct in the UI crate is a holder of this table or
/// named below with the reason that it is not a window or dialog of its own. A new one fails.
#[test]
fn every_holder_of_a_setup_is_in_the_table() {
    // Structs with a `setup` field that are not a window or dialog that stands open: each is
    // built and used in one step, or is read at the moment of use against the document.
    const NOT_A_WINDOW: [&str; 9] = [
        "DxfUnitsPrompt",  // a held drawing: the answer imports into the setup that was active when it was dropped
        "TextDraft",       // text on a page of its setup; Setup and New setup wait while text is typed
        "PointsPick",      // lay-on-three-points of one setup, a viewport mode, not a window
        "PlanePick",       // lay-on-a-plane of one setup, a viewport mode
        "CylinderPick",    // lay-on-a-cylinder of one setup, a viewport mode
        "OriginPick",      // the origin point pick of one setup, a viewport mode
        "WcsPick",         // the work-zero pick of one setup, a viewport mode
        "AxisDraft",       // in-plane axis picks of one setup, a viewport mode
        "HoldingEdit",     // a number on its way to the queue, one frame
    ];
    const IN_TABLE: [&str; 8] = [
        "MachineEditor", "SaveFixtureDraft", "InsertFixtureDraft", "ViseDraft", "PlateDraft", "AccessoryDraft", "FixtureProfileDraft", "MachinesPane",
    ];
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found: Vec<String> = Vec::new();
    let mut stack = vec![root];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("src").flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().is_some_and(|n| n != "tests") {
                    stack.push(path);
                }
                continue;
            }
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("read");
            let mut current = String::new();
            for line in text.lines() {
                let t = line.trim_start();
                if let Some(rest) = t.strip_prefix("pub struct ").or_else(|| t.strip_prefix("pub(crate) struct ")) {
                    current = rest.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or_default().to_owned();
                }
                let holds = t.starts_with("pub setup: String,") || t.starts_with("pub setup: Option<String>,") || t.starts_with("pub window: Option<String>,");
                if holds && !current.is_empty() {
                    found.push(current.clone());
                }
            }
        }
    }
    found.sort();
    found.dedup();
    let unknown: Vec<&String> = found.iter().filter(|n| !IN_TABLE.contains(&n.as_str()) && !NOT_A_WINDOW.contains(&n.as_str())).collect();
    assert!(unknown.is_empty(), "{unknown:?} hold a setup: add each to the table (holders) or say why it is not a window");
    for name in IN_TABLE {
        assert!(found.iter().any(|f| f == name), "{name} is listed but no longer holds a setup: take it out of the list");
    }
}
