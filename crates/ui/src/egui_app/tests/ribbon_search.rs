//! #5499 (UI revD slice 7a): the ribbon's command search and its Fold /
//! Open button, at the right end of the tab row.
//! Gate map: covers ui::egui_app::panes::ribbon_search, ui::egui_app::panes::ribbon_search_ui, ui::ribbon_tabs.
//! Provenance: our own tests over our own egui ribbon; no HSMWorks material.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use crate::ribbon_tabs::WorkTab;

use super::panes::Cmd;
use super::*;

fn shell() -> Harness<'static, ShellUi> {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1366.0, 768.0))
        .build_ui_state(frame, ShellUi::seeded());
    h.run();
    h
}

fn search_for(h: &mut Harness<'static, ShellUi>, text: &str) {
    let view = &mut h.state_mut().state.ribbon_view;
    view.open_search();
    view.search = text.to_owned();
    h.run_steps(3);
}

#[test]
fn search_finds_a_command_on_another_tab_and_runs_it() {
    let mut h = shell();
    assert_eq!(h.state().state.ribbon_view.active(camcraft_app::machine::Kind::Mill), WorkTab::Setup);
    assert!(h.query_by_role_and_label(Role::Button, "Paths").is_none(), "Paths is not on the Setup tab");
    let found = panes::search_hits(&h.state().state, "paths");
    assert_eq!(found.first().map(|x| x.cmd), Some(Cmd::Paths), "{found:?}");
    assert!(found[0].live);
    assert!(found[0].path.ends_with("Inspect"), "the row names its place: {}", found[0].path);
    // By keyword (the tab's word) and by name, the type-ahead list.
    assert!(panes::search_hits(&h.state().state, "contour").iter().any(|x| x.name == "Contour"));
    assert!(panes::search_hits(&h.state().state, "drill").iter().any(|x| matches!(x.cmd, Cmd::Create(_))));
    assert!(panes::search_hits(&h.state().state, "   ").is_empty());
    // A click on the row runs the command of the button.
    assert!(!h.state().state.show_all_paths);
    search_for(&mut h, "paths");
    h.get_by_role_and_label(Role::Button, "Paths").click();
    h.run_steps(3);
    assert!(h.state().state.show_all_paths, "the click ran Paths");
    assert!(h.state().state.ribbon_view.search.is_empty(), "the field is cleared after a run");
    assert!(!h.state().state.ribbon_view.search_open);
    // Enter runs the highlighted row.
    search_for(&mut h, "paths");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(!h.state().state.show_all_paths, "Enter ran Paths again");
}

#[test]
fn the_search_lists_menu_only_commands_of_the_command_table_and_runs_them() {
    let mut h = shell();
    // Settings has a File menu row and no ribbon cell: found by name, by
    // its menu path, and by the menu's word.
    for q in ["settings", "file settings", "file"] {
        let found = panes::search_hits(&h.state().state, q);
        assert!(found.iter().any(|x| x.cmd == Cmd::Settings), "{q}: {found:?}");
    }
    let found = panes::search_hits(&h.state().state, "settings");
    let hit = found.iter().find(|x| x.cmd == Cmd::Settings).expect("Settings is listed");
    assert!(hit.path.starts_with("File"), "the row names its menu path: {}", hit.path);
    assert!(hit.live);
    assert!(!h.state().state.settings.open);
    search_for(&mut h, "settings");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(h.state().state.settings.open, "Enter ran Settings through the same dispatch");
    // The other menu-only rows are listed too; a disabled one shows its reason.
    for (q, cmd) in [("quit", Cmd::Quit), ("paste", Cmd::Paste), ("copy", Cmd::Copy), ("projection", Cmd::Projection)] {
        let found = panes::search_hits(&h.state().state, q);
        assert!(found.iter().any(|x| x.cmd == cmd), "{q}: {found:?}");
    }
    let paste = panes::search_hits(&h.state().state, "paste").into_iter().find(|x| x.cmd == Cmd::Paste).unwrap();
    assert!(!paste.live && paste.why.is_some(), "Paste with an empty clipboard says why: {paste:?}");
}

#[test]
fn a_disabled_command_cannot_run_from_search() {
    let mut h = shell();
    let found = panes::search_hits(&h.state().state, "redo");
    let redo = found.iter().find(|x| x.cmd == Cmd::Redo).expect("Redo is found");
    assert!(!redo.live);
    assert_eq!(redo.why.as_deref(), Some("Nothing to redo"));
    search_for(&mut h, "redo");
    // The Redo cell of the Setup tab and the search row share the name:
    // the row is the one that carries the reason.
    let rows: Vec<_> = h
        .get_all_by_role_and_label(Role::Button, "Redo")
        .filter(|n| n.accesskit_node().description().is_some_and(|d| d.contains("Nothing to redo")))
        .collect();
    assert!(!rows.is_empty(), "the search lists Redo with its reason");
    assert!(rows.iter().all(|r| r.accesskit_node().is_disabled()), "the row is listed disabled");
    let undo_before = h.state().state.history.can_undo();
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().state.history.can_undo(), undo_before);
    assert!(h.state().state.status.contains("Nothing to redo"), "the status says why: {}", h.state().state.status);
    assert!(!panes::search_run(&mut h.state_mut().state, redo), "the run refuses");
}

#[test]
fn s_focuses_search_and_does_not_fire_while_typing_in_another_field() {
    let mut h = shell();
    assert!(!h.state().state.ribbon_view.search_open);
    h.key_press(egui::Key::S);
    h.run_steps(3);
    assert!(h.state().state.ribbon_view.search_open, "S opens the search");
    assert!(h.ctx.memory(|m| m.focused().is_some()), "and puts the focus in the field");
    assert!(h.state().state.ribbon_view.search.is_empty(), "the S itself is not typed");
    // Esc clears and closes.
    h.state_mut().state.ribbon_view.search = "abc".to_owned();
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!h.state().state.ribbon_view.search_open);
    assert!(h.state().state.ribbon_view.search.is_empty());
    // While another text field has the focus, S is a letter for that field.
    let mut h = Harness::builder()
        .with_size(Vec2::new(400.0, 200.0))
        .build_ui_state(
            |ui, (sh, text): &mut (ShellUi, String)| {
                let field = ui.add(egui::TextEdit::singleline(text));
                ui.ctx().accesskit_node_builder(field.id, |b| b.set_label("Other field"));
                panes::take_search_key(ui, &mut sh.state);
            },
            (ShellUi::seeded(), String::new()),
        );
    h.run();
    h.get_by_role(Role::TextInput).click();
    h.run_steps(2);
    h.get_by_role(Role::TextInput).type_text("s");
    h.run_steps(2);
    assert_eq!(h.state().1, "s", "the letter went to the field");
    assert!(!h.state().0.state.ribbon_view.search_open, "S did not open the search while typing");
}

#[test]
fn fold_hides_the_command_row_and_open_brings_it_back() {
    let mut h = shell();
    let open_h = h.state().viewport_points[1];
    h.get_by_role_and_label(Role::Button, "Tools").rect();
    h.get_by_role_and_label(Role::Button, panes::FOLD_NAME).click();
    h.run_steps(4);
    assert!(h.state().state.ribbon_view.folded);
    assert!(h.query_by_role_and_label(Role::Button, "Tools").is_none(), "the command row is gone");
    h.get_by_role_and_label(Role::Tab, "Setup");
    h.get_by_role_and_label(Role::Button, panes::OPEN_NAME);
    let pal = theme::current();
    let gain = h.state().viewport_points[1] - open_h;
    // #5889: the command row is the kit's group (icon-only under 800 points).
    let row = panes::ribbon_panel_h(&pal, 768.0) - panes::ribbon_panel_h_for(&pal, 768.0, true);
    assert!(gain >= row - 1.0, "the view gains the command row: {gain} of {row}");
    assert!(
        (panes::ribbon_panel_h_for(&pal, 768.0, true) - pal.ribbon_tab_h - 2.0 * panes::RIBBON_GAP_Y).abs() < 0.5,
        "the panel is the tab row and the gaps"
    );
    h.get_by_role_and_label(Role::Button, panes::OPEN_NAME).click();
    h.run_steps(4);
    assert!(!h.state().state.ribbon_view.folded);
    h.get_by_role_and_label(Role::Button, "Tools");
    assert!((h.state().viewport_points[1] - open_h).abs() < 1.0, "the view gives the room back");
}

#[test]
fn the_fold_state_stays_for_the_session() {
    let mut h = shell();
    h.state_mut().state.ribbon_view.folded = true;
    h.run_steps(3);
    // A tab pick, a mode switch and a search keep the fold.
    h.get_by_role_and_label(Role::Tab, "Simulate").click();
    h.run_steps(2);
    crate::machine_modes::set_machine_mode(&mut h.state_mut().state, camcraft_app::machine::Kind::Lathe);
    // #5489: the seed has operations, so the switch asks first.
    crate::machine_modes::resolve_machine_mode(&mut h.state_mut().state, true);
    h.run_steps(3);
    assert!(h.state().state.ribbon_view.folded);
    // Search still runs a command on a folded ribbon.
    search_for(&mut h, "paths");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(h.state().state.show_all_paths);
    assert!(h.state().state.ribbon_view.folded);
}

#[test]
fn the_search_and_fold_stand_at_the_right_of_the_tab_row_at_1366_and_1024() {
    for (w, hgt) in [(1366.0, 768.0), (1024.0, 640.0)] {
        let mut h = Harness::builder()
            .with_size(Vec2::new(w, hgt))
            .build_ui_state(frame, ShellUi::seeded());
        h.run();
        let fold = h.get_by_role_and_label(Role::Button, panes::FOLD_NAME).rect();
        let tabs: Vec<egui::Rect> = ["Setup", "Post"].iter().map(|t| h.get_by_role_and_label(Role::Tab, t).rect()).collect();
        let pal = theme::current();
        assert!(fold.right() <= w - 8.0 + 0.5 && fold.right() > w - 80.0, "{w}: Fold at the right end: {fold:?}");
        assert!(fold.top() >= 0.0 && fold.bottom() <= pal.ribbon_tab_h + 60.0, "{w}: in the tab row");
        for t in &tabs {
            assert!(t.right() <= fold.left(), "{w}: the tabs end before Fold");
            assert!((t.center().y - fold.center().y).abs() < 8.0, "{w}: one row");
        }
        // The search field is left of Fold and clear of the tabs.
        let field = super::structural::painted(&h);
        assert!(field.iter().any(|(t, _)| t == "Search commands"), "{w}: the hint stands in the field");
        let hint = field.iter().find(|(t, _)| t == "Search commands").map(|(_, p)| *p).expect("hint");
        assert!(hint.x < fold.left() && hint.x > tabs[1].right(), "{w}: the field is between the tabs and Fold ({hint:?})");
        // The open list at the right edge stays in the window.
        search_for(&mut h, "p");
        let row = h.get_all_by_role(Role::Button).find(|b| b.accesskit_node().description().is_some_and(|d| d.contains('›')));
        if let Some(r) = row {
            let r = r.rect();
            assert!(r.right() <= w + 0.5 && r.left() >= 0.0, "{w}: the list row is inside the window: {r:?}");
        }
    }
}

#[test]
fn the_tabs_overflow_door_stays_left_of_the_search_and_fold_in_a_narrow_window() {
    let mut h = Harness::builder()
        .with_size(Vec2::new(600.0, 640.0))
        .build_ui_state(frame, ShellUi::seeded());
    h.run();
    let fold = h.get_by_role_and_label(Role::Button, panes::FOLD_NAME).rect();
    let door = h.get_by_role_and_label(Role::Button, panes::OVERFLOW_NAME).rect();
    assert!(door.right() <= fold.left(), "the \"»\" door ends before Fold: {door:?} {fold:?}");
    let hint = super::structural::painted(&h).into_iter().find(|(t, _)| t == "Search commands").map(|(_, p)| p);
    if let Some(p) = hint {
        assert!(p.x > door.right() && p.x < fold.left(), "the field stands between the door and Fold ({p:?})");
    }
}

#[test]
fn s_opens_the_search_while_a_workflow_tab_holds_the_focus() {
    let mut h = shell();
    h.get_by_role_and_label(Role::Tab, "2D").click();
    h.run_steps(3);
    assert!(h.ctx.memory(|m| m.focused().is_some()), "the clicked tab holds the focus");
    h.key_press(egui::Key::S);
    h.run_steps(3);
    assert!(h.state().state.ribbon_view.search_open, "S opens the search from a focused tab");
    assert!(h.state().state.ribbon_view.search.is_empty(), "the S itself is not typed");
}

// #6443: the field rows of the open operation, through the real search.
mod op_field_search;
