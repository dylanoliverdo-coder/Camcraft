//! #9760, #9761: the command search by real keys. Key S opens it at each width (under 800 points its
//! field stands in the bar while it is open), Escape closes it, and the Enter that runs a pick is
//! spent: the menu, window or dialog that the pick opens does not read it again.
//! Gate map: covers ui::egui_app::panes (app_bar, ribbon_search_ui, app_bar_view).
//! Provenance: our own tests over our own shell; no vendor material.

use egui::Event;

use super::*;

/// Open the search with key S, type `query`, and press Enter: real key events, one frame apart.
pub(in crate::egui_app::tests) fn search_by_keys(h: &mut H, query: &str) {
    h.key_press(egui::Key::S);
    h.run_steps(3);
    h.input_mut().events.push(Event::Text(query.to_owned()));
    h.run_steps(3);
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
}

fn at(width: f32, height: f32) -> H {
    let mut h = Harness::builder().with_size(Vec2::new(width, height)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(4);
    h
}

fn field_drawn(h: &H) -> bool {
    h.query_all_by_label(panes::SEARCH_NAME).next().is_some()
}

/// Key S under 800 points: the field stands in the bar while the search is open, Escape closes it
/// (`search_open` is false again, so the Escape of an operation page works: `op_page/keys.rs`).
/// At 1024 points the same keys do the same.
#[test]
fn key_s_opens_the_search_at_each_width_and_escape_closes_it() {
    for (width, shown_closed) in [(768.0, false), (1024.0, true)] {
        let mut h = at(width, 600.0);
        assert_eq!(field_drawn(&h), shown_closed, "{width}: the field of a closed search");
        h.key_press(egui::Key::S);
        h.run_steps(4);
        assert!(h.state().state.ribbon_view.search_open, "{width}: key S opens the search");
        assert!(field_drawn(&h), "{width}: the field is drawn while the search is open");
        h.key_press(egui::Key::Escape);
        h.run_steps(4);
        assert!(!h.state().state.ribbon_view.search_open, "{width}: Escape closes the search");
        assert_eq!(field_drawn(&h), shown_closed, "{width}: the field goes with it under 800 points");
    }
}

/// "Panels" and Enter by real keys: the View menu opens and stays open, and the Browser stays on.
#[test]
fn the_search_for_panels_with_enter_opens_the_view_menu_and_presses_nothing_in_it() {
    let mut h = at(1366.0, 768.0);
    let browser = h.state().state.panels_open.get(crate::state::Panel::Browser);
    search_by_keys(&mut h, "Panels");
    assert!(h.query_all_by_role(Role::CheckBox).count() > 0, "the View menu is open with its switch rows");
    assert_eq!(h.state().state.panels_open.get(crate::state::Panel::Browser), browser, "the Enter pressed no row of the menu");
}

/// What the screen shows of one run: the windows and menu rows that are open, the status and the
/// step count of the document.
fn shown(h: &H) -> String {
    let st = &h.state().state;
    format!(
        "windows {} rows {} status {:?} doc {} steps {} target {:?}",
        h.query_all_by_role(Role::Window).count(),
        h.query_all_by_role(Role::MenuItem).count() + h.query_all_by_role(Role::CheckBox).count(),
        *st.status,
        st.doc_version,
        st.history.done_entry_ids().len(),
        st.ui_target
    )
}

/// Every entry of the command search that opens a menu, a window or a dialog: the same entry run by
/// the keys S, its name and Enter leaves the screen as the run of the pick alone does. An Enter that
/// pressed something in what the pick opened shows as a difference. The native file dialogs and the
/// commands that close the window are not run.
#[test]
fn the_enter_that_runs_a_pick_presses_nothing_in_what_it_opens() {
    let mut queries: Vec<String> = panes::TABLE.iter().map(|r| r.label.to_owned()).collect();
    queries.extend(panes::library_menu::WINDOWS.iter().map(|w| w.row.trim_end_matches('\u{2026}').to_owned()));
    queries.sort();
    queries.dedup();
    let (mut compared, mut skipped) = (0, 0);
    for query in &queries {
        // The run of the pick alone: it tells whether the entry opens anything.
        let mut direct = at(1366.0, 768.0);
        let before = shown(&direct);
        let Some(hit) = panes::search_hits(&direct.state().state, query).into_iter().next().filter(|h| h.field.is_none() && h.live) else { continue };
        panes::search_run(&mut direct.state_mut().state, &hit);
        let queued = format!("{:?}", direct.state().state.pending);
        if ["Dialog", "Quit", "Close", "Open", "Import", "NewDocument"].iter().any(|w| queued.contains(w)) {
            skipped += 1;
            continue;
        }
        direct.run_steps(5);
        let want = shown(&direct);
        if want == before {
            continue;
        }
        let mut keyed = at(1366.0, 768.0);
        search_by_keys(&mut keyed, query);
        assert_eq!(shown(&keyed), want, "the keys S, {query:?}, Enter leave the screen as the pick alone does");
        compared += 1;
    }
    assert!(compared >= 8, "the entries that open something were compared: {compared} (skipped {skipped}) of {}", queries.len());
}

/// The search knows the cells of a group and the libraries: "ribbon setup" finds Setup with its
/// place, and "library <name>" finds each library with its place in the Library menu; the keys S,
/// the words and Enter open the library.
#[test]
fn the_search_finds_the_setup_button_and_each_library_with_its_place() {
    let h = at(1366.0, 768.0);
    let first = |q: &str| panes::search_hits(&h.state().state, q).into_iter().next().unwrap_or_else(|| panic!("a result for {q:?}"));
    let setup = first("ribbon setup");
    assert_eq!((setup.cmd, setup.path.as_str()), (panes::Cmd::Setups, "Ribbon \u{203a} Setup"), "{setup:?}");
    for w in &panes::library_menu::WINDOWS {
        let hit = first(&format!("library {}", w.row.trim_end_matches('\u{2026}').to_lowercase()));
        assert_eq!((hit.library, hit.path.as_str()), (Some(w.library), format!("Library \u{203a} {}", w.row).as_str()), "{hit:?}");
    }
    let mut h = at(1366.0, 768.0);
    search_by_keys(&mut h, "library machines");
    assert!(h.state().state.machines_pane.window.is_some(), "the keys open the Machines window");
}
