//! Flow v2 slice 35: stars and "My tools" in the tool library, through the
//! real shell: a star is a line of the preferences and no command; the
//! Library page starts on the starred tools; a tool of the document goes
//! into the user's library with its holder and comes back with it in one undo
//! step; Remove asks and leaves the document alone; a file that does not read
//! hides no shipped tool.
//! Gate map: covers ui::egui_app::tool_library_dialog and app::my_tools.
//! Provenance: our own tests over our own store; no HSMWorks material
//! involved.

use std::path::PathBuf;

use camcraft_app::{model, my_tools as store, tool_body};
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::super::tool_library_editor::{H, click_window_button, library_window};
use super::super::tool_library_mockup::{HOLDER, seeded_in_holder};
use super::*;
use crate::egui_app::library_view::list::{ADD as STAR, REMOVE as UNSTAR};
use crate::egui_app::tool_library_dialog::shelf_rows::{ALL, FAVOURITES, MINE, MY_TOOLS, SHIPPED};
use crate::egui_app::tool_library_dialog::{item_actions, list};
use crate::state::{CommandKind, ToolSource};

mod add;
mod lands;

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-ui-my-tools-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The window on `source`, with the user's library in `dir`.
fn open(h: &mut H, dir: &std::path::Path, source: ToolSource) {
    let st = &mut h.state_mut().state;
    st.close_tool_library();
    st.tool_list.mine.dir = Some(Some(dir.to_path_buf()));
    st.open_tool_library();
    st.close_tool_in_library();
    if let Some(v) = st.tool_library.as_mut() {
        v.source = source;
    }
    h.run_steps(4);
}

fn select(h: &mut H, id: &str) {
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        let page = if v.source == ToolSource::Document { &mut v.shelf.document } else { &mut v.shelf.library };
        page.selected = Some(id.to_owned());
        page.browse.open = Some((0..12).collect());
    }
    h.run_steps(3);
}

fn ids(h: &H) -> Vec<String> {
    h.state().state.tool_list.shelf.view().groups.iter().flat_map(|g| g.rows.iter().map(|r| r.pick.clone())).collect()
}

fn segment(h: &mut H, at: usize) {
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.shelf.library.browse.source = at;
    }
    h.run_steps(3);
}

#[test]
fn a_star_is_a_preference_and_the_library_starts_on_the_starred_tools() {
    let dir = folder("star");
    let mut h = shell_harness();
    let file = dir.join(camcraft_app::prefs::FILE_NAME);
    std::fs::create_dir_all(&dir).expect("folder");
    h.state_mut().state.load_prefs_from(file.clone());
    h.run_steps(2);
    open(&mut h, &dir, ToolSource::Catalog);
    let at = |h: &H| h.state().state.tool_library.as_ref().map(|v| v.shelf.library.browse.source);
    assert_eq!(at(&h), Some(ALL), "no star: All");
    select(&mut h, "EM-0800-4FL");
    let done = h.state().state.history.done_len();
    click_window_button(&mut h, STAR);
    assert_eq!(camcraft_app::prefs::load(&file).0.library.favorite_tools, ["shipped:EM-0800-4FL"], "in the preferences file");
    assert_eq!(h.state().state.history.done_len(), done, "a star is no command");
    open(&mut h, &dir, ToolSource::Catalog);
    assert_eq!((at(&h), ids(&h)), (Some(FAVOURITES), vec!["EM-0800-4FL".to_owned()]));
    select(&mut h, "EM-0800-4FL");
    click_window_button(&mut h, UNSTAR);
    assert!(ids(&h).is_empty() && h.state().state.session_prefs.library.favorite_tools.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_document_tool_goes_into_my_tools_with_its_holder_and_comes_back_in_one_undo_step() {
    let dir = folder("round");
    let mut h = shell_harness();
    h.run_steps(2);
    let name = seeded_in_holder(&mut h);
    open(&mut h, &dir, ToolSource::Document);
    select(&mut h, &name);
    let done = h.state().state.history.done_len();
    click_window_button(&mut h, item_actions::SAVE_MINE);
    let saved = store::load(&store::library_path(&dir)).expect("reads");
    assert_eq!(saved.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), [name.as_str()]);
    assert_eq!(h.state().state.history.done_len(), done, "a file edit is no command");
    assert!(h.state().state.session_prefs.library.tool_is_favorite(&format!("mine:{name}")), "an added tool is starred");
    // The document loses the tool: it comes back from the library.
    h.state_mut().state.pending.push_back(CommandKind::DeleteTool(name.clone()));
    h.run_steps(4);
    assert!(!h.state().state.tool_names().contains(&name), "the document has no such tool now: {}", h.state().state.status);
    open(&mut h, &dir, ToolSource::Catalog);
    segment(&mut h, MY_TOOLS);
    let id = format!("mine:{name}");
    assert_eq!(ids(&h), std::slice::from_ref(&id), "My tools lists the user's tools only");
    segment(&mut h, SHIPPED);
    assert!(!ids(&h).is_empty() && !ids(&h).contains(&id), "Shipped lists none of them");
    segment(&mut h, MY_TOOLS);
    select(&mut h, &id);
    let done = h.state().state.history.done_len();
    click_window_button(&mut h, list::ADD);
    let holder = |h: &H| {
        let w = &h.state().state.world;
        model::find_by_name(w, &name).and_then(|e| tool_body::body_of(w, &e)).and_then(|b| b.library).map(|r| r.entry)
    };
    assert_eq!(holder(&h).as_deref(), Some(HOLDER), "with its holder; status: {}", h.state().state.status);
    assert_eq!(h.state().state.history.done_len(), done + 1, "one undo step");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(4);
    assert!(!h.state().state.tool_names().contains(&name), "one undo takes it away");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn astra24_library_card_draws_the_saved_cutter_and_holder() {
    use super::super::tool_body::TOOL;
    use crate::egui_app::tool_library_dialog::model as preview;
    use camcraft_app::cutter_fit::{self, Neck};

    let dir = folder("card");
    let path = store::library_path(&dir);
    let mut source = shell_harness();
    source.run_steps(2);
    let tool = super::super::tool_library_editor::tool(&source, TOOL);
    let points = cutter_fit::necked(&tool, Neck { d: 5.0, len: 10.0 }).expect("neck fits");
    for edit in [
        CommandKind::SetToolCutter { name: TOOL.into(), points: Some(points) },
        CommandKind::SetToolHolder { name: TOOL.into(), entry: "BT30 ER20".into(), gauge: None, projection: None },
    ] {
        source.state_mut().state.pending.push_back(edit);
        source.run_steps(2);
    }
    store::add_from(&source.state().state.world, TOOL, &path).expect("save to My tools");
    let saved = store::load(&path).expect("read").pop().expect("tool");
    let outline = saved.cutter.expect("saved cutter").outline();
    let bands = tool_body::checked_bands(&tool, &saved.body.expect("saved holder")).expect("bands");
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::blank());
    h.run_steps(2);
    open(&mut h, &dir, ToolSource::Catalog);
    select(&mut h, TOOL);
    let bare = preview::last_card().expect("shipped tool");
    assert_ne!(bare.steel, outline);
    select(&mut h, &format!("mine:{TOOL}"));
    let card = preview::last_card().expect("saved tool");
    assert_eq!((&card.steel, &card.bands), (&outline, &bands), "the drawing must follow the selected library");
    assert_eq!(card.holder_name.as_deref(), Some("BT30 ER20"));
    let builds = preview::builds();
    h.run_steps(3);
    assert_eq!(preview::builds(), builds, "a still frame reuses the saved drawing");
    assert!(h.state().state.tool_names().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn duplicate_makes_a_starred_copy_and_remove_asks_and_leaves_the_document_alone() {
    let dir = folder("copy");
    let mut h = shell_harness();
    h.run_steps(2);
    open(&mut h, &dir, ToolSource::Catalog);
    let before = h.state().state.tool_names();
    select(&mut h, "EM-0800-4FL");
    library_window(&h).get_by_role_and_label(Role::ComboBox, item_actions::MORE).click();
    h.run_steps(3);
    assert!(h.get_by_role_and_label(Role::Button, item_actions::REMOVE).accesskit_node().is_disabled(), "a shipped tool cannot be removed");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    click_window_button(&mut h, item_actions::DUPLICATE);
    click_window_button(&mut h, item_actions::DUPLICATE);
    let names = || store::load(&store::library_path(&dir)).expect("reads").into_iter().map(|t| t.name).collect::<Vec<_>>();
    assert_eq!(names(), ["EM-0800-4FL", "EM-0800-4FL (2)"], "a copy never replaces a tool");
    let selected = h.state().state.tool_library.as_ref().and_then(|v| v.shelf.library.selected.clone());
    assert_eq!(selected.as_deref(), Some("mine:EM-0800-4FL (2)"), "the copy is selected");
    click_window_button(&mut h, item_actions::REMOVE);
    assert_eq!(names().len(), 2, "it asks first");
    h.get_by_role_and_label(Role::Button, "Cancel").click();
    h.run_steps(3);
    assert_eq!(names().len(), 2);
    click_window_button(&mut h, item_actions::REMOVE);
    h.get_by_role_and_label(Role::Button, &crate::egui_app::kit_prompt::named("Remove", &["EM-0800-4FL (2)".to_owned()])).click();
    h.run_steps(4);
    assert_eq!(names(), ["EM-0800-4FL"]);
    assert_eq!(h.state().state.session_prefs.library.favorite_tools, ["mine:EM-0800-4FL"], "its star went with it");
    assert_eq!(h.state().state.tool_names(), before);
    // Another CamCraft changes the file: the next visit shows it.
    segment(&mut h, ALL);
    let mine = |h: &H| ids(h).iter().any(|id| id.starts_with("mine:"));
    assert!(mine(&h));
    std::fs::remove_file(store::library_path(&dir)).expect("the file goes");
    open(&mut h, &dir, ToolSource::Catalog);
    segment(&mut h, ALL);
    assert!(!mine(&h) && !ids(&h).is_empty(), "a new visit reads the file again");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two rows of one name: the own one says so, under All and Favourites and
/// also when both are in the document; a star and Remove take the own one.
#[test]
fn an_own_tool_is_told_from_the_shipped_one_of_the_same_name() {
    const NAME: &str = "EM-0800-4FL";
    let (own, shipped) = (format!("mine:{NAME}"), NAME.to_owned());
    let dir = folder("twins");
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(2);
    open(&mut h, &dir, ToolSource::Catalog);
    select(&mut h, &shipped);
    click_window_button(&mut h, item_actions::DUPLICATE);
    let favourites = |h: &H| h.state().state.session_prefs.library.favorite_tools.clone();
    assert_eq!(favourites(&h), std::slice::from_ref(&own), "the star of the copy is not the shipped one's");
    let rows_marked = |h: &H| {
        let win = library_window(h);
        let marks: Vec<egui::Rect> = win.query_all_by_role_and_label(Role::Label, MINE).map(|n| n.rect()).collect();
        let mut rows: Vec<egui::Rect> = win.query_all_by_role_and_label(Role::Button, NAME).map(|n| n.rect()).collect();
        rows.sort_by(|a, b| a.top().total_cmp(&b.top()));
        rows.iter().map(|r| marks.iter().filter(|m| r.contains_rect(**m)).count()).collect::<Vec<_>>()
    };
    segment(&mut h, ALL);
    assert_eq!(ids(&h).iter().filter(|i| **i == own || **i == shipped).collect::<Vec<_>>(), [&own, &shipped], "the own tool stands first");
    assert_eq!(rows_marked(&h), [1, 0], "All: the own row has the mark, the shipped one has not");
    // Both are starred: Favourites shows both, and unstarring one leaves the other.
    select(&mut h, &shipped);
    click_window_button(&mut h, STAR);
    segment(&mut h, FAVOURITES);
    assert_eq!((ids(&h), rows_marked(&h)), (vec![own.clone(), shipped.clone()], vec![1, 0]), "Favourites");
    select(&mut h, &own);
    click_window_button(&mut h, UNSTAR);
    assert_eq!((favourites(&h), ids(&h)), (vec![format!("shipped:{NAME}")], vec![shipped.clone()]), "only the own star goes");
    segment(&mut h, ALL);
    select(&mut h, &own);
    click_window_button(&mut h, list::ADD);
    assert!(h.state().state.tool_names().contains(&shipped), "the document has the tool now: {}", h.state().state.status);
    assert_eq!(rows_marked(&h), [1, 0], "State says \"in project\" on both rows, the mark still tells them apart");
    // Remove takes the own one, and the star of the shipped one stays.
    select(&mut h, &own);
    click_window_button(&mut h, item_actions::REMOVE);
    h.get_by_role_and_label(Role::Button, &crate::egui_app::kit_prompt::named("Remove", std::slice::from_ref(&shipped))).click();
    h.run_steps(4);
    assert!(!ids(&h).contains(&own) && ids(&h).contains(&shipped), "the shipped tool stays: {:?}", ids(&h));
    assert_eq!(favourites(&h), [format!("shipped:{NAME}")]);
    assert_eq!(rows_marked(&h), [0]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A long name is cut, never the mark behind it.
#[test]
fn a_long_name_leaves_the_mark_whole() {
    const LONG: &str = "Roughing end mill 8 mm for stainless steel, long reach, coated";
    let dir = folder("long");
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(2);
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").expect("shipped").1;
    h.state_mut().state.pending.push_back(CommandKind::AddTool { name: LONG.into(), tool });
    h.run_steps(3);
    store::add_from(&h.state().state.world, LONG, &store::library_path(&dir)).expect("saved");
    open(&mut h, &dir, ToolSource::Catalog);
    segment(&mut h, MY_TOOLS);
    let win = library_window(&h);
    let mark = win.query_all_by_role_and_label(Role::Label, MINE).next().expect("the mark").rect();
    let head = win.query_all_by_role_and_label(Role::Button, "Ø mm").next().expect("the head after Name").rect();
    assert!(mark.right() <= head.left(), "the mark {mark:?} stands before the next column {head:?}");
    let name = win.query_all_by_role_and_label(Role::Label, LONG).map(|n| n.rect()).find(|r| r.top() < mark.bottom() && r.bottom() > mark.top()).expect("the name");
    assert!(name.left() < mark.left(), "the mark stands behind the name: {name:?} {mark:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_library_file_that_does_not_read_is_said_and_hides_no_shipped_tool() {
    let dir = folder("broken");
    std::fs::create_dir_all(&dir).expect("folder");
    let path = store::library_path(&dir);
    std::fs::write(&path, "{ not a library").expect("write");
    let mut h = shell_harness();
    h.run_steps(2);
    open(&mut h, &dir, ToolSource::Catalog);
    assert!(library_window(&h).query_all_by_label_contains("My tools could not be read. Your file is unchanged: my-tools.camtools").next().is_some());
    assert!(ids(&h).contains(&"EM-0800-4FL".to_owned()));
    select(&mut h, "EM-0800-4FL");
    click_window_button(&mut h, item_actions::DUPLICATE);
    assert_eq!(std::fs::read_to_string(&path).ok().as_deref(), Some("{ not a library"), "it is never written over");
    let _ = std::fs::remove_dir_all(&dir);
}
