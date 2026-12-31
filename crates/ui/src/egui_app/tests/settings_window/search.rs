//! #5957: the kit's search over every page of the Settings window. Typing
//! in the window goes to the search field; the rows that match stay, from
//! every page, and the rest go; Enter opens the first result on its page;
//! a search with no match says so. A page's name finds its rows too.
//! Gate map: covers ui::egui_app::settings_rows, ui::egui_app::settings_window.
//! Provenance: our own tests over our own window; no vendor material.

use super::*;

/// The texts painted inside the window now.
fn shown(h: &H) -> Vec<String> {
    super::super::structural::painted(h).into_iter().map(|(text, _)| text).collect()
}

fn search(h: &mut H, text: &str) {
    h.event(egui::Event::Text(text.into()));
    // The first pass learns the matches; the next ones draw them.
    h.run_steps(4);
}

#[test]
fn a_search_keeps_the_matching_rows_of_every_page() {
    let dir = temp_dir("search");
    let mut h = open_on(&dir, Section::Appearance);
    search(&mut h, "anti");
    assert_eq!(h.state().state.settings.filter, "anti", "typing in the window goes to the search");
    let texts = shown(&h);
    assert!(texts.iter().any(|t| t == settings::ANTIALIAS), "the Graphics row matches: {texts:?}");
    assert!(!texts.iter().any(|t| t == settings::THEME), "a row that does not match goes: {texts:?}");
    assert!(!texts.iter().any(|t| t == moved::OFFLINE_ONLY), "a page with no match goes: {texts:?}");
}

#[test]
fn enter_opens_the_first_result_on_its_page() {
    let dir = temp_dir("search-enter");
    let mut h = open_on(&dir, Section::Appearance);
    search(&mut h, "holders");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    let st = &h.state().state;
    assert_eq!(st.settings.section, Section::Tools as usize, "the result's page is shown");
    assert!(st.settings.filter.is_empty(), "opening a result leaves the search");
    assert!(window_open(&h), "Enter opens a result; it is not OK");
}

#[test]
fn a_search_with_no_match_says_so_and_escape_clears_it() {
    let dir = temp_dir("search-none");
    let mut h = open_on(&dir, Section::Graphics);
    search(&mut h, "zqxv");
    let texts = shown(&h);
    assert!(texts.iter().any(|t| t == "No setting matches"), "the empty result is named: {texts:?}");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.state().state.settings.filter.is_empty(), "the first Esc clears the search");
    assert!(window_open(&h), "and leaves the window open");
    assert_eq!(h.state().state.settings.section, Section::Graphics as usize, "back on the page it started from");
}

#[test]
fn a_page_name_finds_its_rows() {
    let dir = temp_dir("search-page");
    let mut h = open_on(&dir, Section::Appearance);
    search(&mut h, "updates");
    let texts = shown(&h);
    assert!(texts.iter().any(|t| t == settings::CHECK_FOR_UPDATES), "{texts:?}");
}

#[test]
fn a_search_finds_an_appearance_row_by_the_word_its_dropdown_shows() {
    // The kit dropdowns tell the search the word they show (#5957): the
    // theme "Dark" and the scale "100 %" find their rows. An egui combo
    // box did not.
    let dir = temp_dir("search-dropdown-value");
    let mut h = open_on(&dir, Section::Graphics);
    search(&mut h, "dark");
    let texts = shown(&h);
    assert!(texts.iter().any(|t| t == settings::THEME), "the theme row matches its shown word: {texts:?}");
    assert!(!texts.iter().any(|t| t == settings::ANTIALIAS), "a row without the word goes: {texts:?}");
}
