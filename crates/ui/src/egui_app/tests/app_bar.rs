//! #5232 (revD slice 6): the application bar. It draws with the kit's bar,
//! names the document in one tab and the menus by their AccessKit names,
//! and its quick actions run the same commands as the ribbon cells. Its
//! named layout test is `layout_window_app_bar`. The revD order, the menu
//! type and spacing, the tab's close button and fill have a test each.
//! Gate map: covers ui::egui_app::panes, ui::egui_app::shell.
//! Provenance: our own tests over our own bar; no vendor material.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::*;

type H = Harness<'static, ShellUi>;

fn create_setup(h: &mut H) {
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run();
}

/// The bar shows the app's name, the document's name in its one tab, each
/// menu by its "<title> menu" name, and its own buttons.
#[test]
fn the_app_bar_names_the_document_and_the_menus() {
    let mut h = shell_harness();
    h.run_steps(3);
    let name = panes::document_name(&h.state().state);
    assert!(name.trim_start_matches('*') == "Untitled", "a document without a file is Untitled: {name:?}");
    assert!(h.query_by_role_and_label(Role::Tab, &name).is_some(), "the one tab names the document");
    for m in panes::Menu::ALL {
        let label = format!("{} menu", m.title());
        let menu = h.get_by_role_and_label(Role::Button, &label);
        assert!(!menu.accesskit_node().is_disabled(), "{} menu is enabled", m.title());
    }
    assert_eq!(panes::FILE_MENU, "File menu");
    for b in [super::super::home::HOME, super::super::settings_drop::SETTINGS, panes::HELP, panes::FEEDBACK, "Donate", panes::HIDE_DONATE] {
        assert!(h.query_by_role_and_label(Role::Button, b).is_some(), "the app bar has no {b:?} button");
    }
    assert!(panes::HELP_URL.starts_with("https://"), "Help opens a secure link");
    assert_eq!(panes::HELP_URL, "https://neotech.github.io/Camcraft/guide/", "Help opens the rendered guide, not the source folder");
    assert!(!panes::HELP_URL.contains("/tree/"), "Help must not open the GitHub source tree");
    let painted = super::structural::painted(&h);
    assert!(painted.iter().any(|(t, _)| t == panes::NAME), "the bar paints the app's name");
    // An edit marks the document as changed in its tab.
    create_setup(&mut h);
    let dirty = panes::document_name(&h.state().state);
    assert_eq!(dirty, "*Untitled", "an edit gives the tab the unsaved mark");
    assert!(h.query_by_role_and_label(Role::Tab, &dirty).is_some(), "the tab shows the unsaved mark");
}

/// The kit's File button opens the File menu with the table's rows.
#[test]
fn the_kit_file_button_opens_the_file_menu() {
    let mut h = shell_harness();
    h.run();
    assert!(h.query_by_role_and_label(Role::Button, "Quit").is_none(), "the File menu starts closed");
    h.get_by_role_and_label(Role::Button, panes::FILE_MENU).click();
    h.run_steps(2);
    assert!(h.query_by_role_and_label(Role::Button, "Quit").is_some(), "the File menu is open with its Quit row");
}

/// Each quick action follows its ribbon cell's enabled rule, and a click
/// runs the same command: Quick Undo takes back what the ribbon's Undo
/// takes back.
#[test]
fn a_quick_action_runs_the_same_command_as_the_ribbon() {
    let mut h = shell_harness();
    h.run_steps(3);
    let names: Vec<&str> = panes::QUICK.iter().map(|q| q.name).collect();
    assert_eq!(names, ["Quick Save", "Quick Undo", "Quick Redo"]);
    for q in &panes::QUICK {
        let live = panes::enabled(q.cmd, &h.state().state);
        let node = h.get_by_role_and_label(Role::Button, q.name);
        assert_eq!(node.accesskit_node().is_disabled(), !live, "{} follows the ribbon's enabled rule", q.name);
    }
    let mut ribbon = shell_harness();
    ribbon.run_steps(3);
    let before = h.state().state.history.done_entry_ids();
    let ribbon_before = ribbon.state().state.history.done_entry_ids();
    assert_eq!(before.len(), ribbon_before.len(), "the two shells start with the same history");
    for x in [&mut h, &mut ribbon] {
        create_setup(x);
        assert!(x.state().state.history.can_undo(), "the setup is one undoable command");
    }
    h.get_by_role_and_label(Role::Button, "Quick Undo").click();
    h.run();
    ribbon.get_by_role_and_label(Role::Button, "Undo").click();
    ribbon.run();
    let quick = &h.state().state;
    assert_eq!(quick.history.done_entry_ids(), before, "Quick Undo took the setup back");
    assert!(quick.history.can_redo(), "the setup waits for a redo");
    assert_eq!(ribbon.state().state.history.done_entry_ids(), ribbon_before, "the ribbon's Undo took the setup back");
    assert!(ribbon.state().state.history.can_redo(), "the ribbon's Undo leaves the same redo");
}

/// #1953: the bar's coarse layout at the smallest supported window. The
/// start zone runs the name, the menus, the quick actions, Home and the
/// document tab, left to right; Donate, Feedback, Help and Settings sit in
/// the right half; all are inside the bar, above the ribbon.
#[test]
fn layout_window_app_bar() {
    let mut h = shell_harness();
    h.set_size(egui::Vec2::new(1366.0, 768.0));
    h.run_steps(3);
    let bar_bottom = 8.0 + panes::menu_bar_h(&theme::current()) + 1.0;
    let width = h.ctx.content_rect().width();
    let (start, tab) = start_zone(&h);
    let mut all = start.clone();
    for b in ["Donate", super::super::settings_drop::SETTINGS, panes::HELP, panes::FEEDBACK] {
        let r = rect(&h, Role::Button, b);
        assert!(r.left() > width * 0.5, "{b} {r:?} sits in the right half");
        assert!(r.left() >= tab.right(), "{b} {r:?} sits right of the document tab {tab:?}; start zone {start:?}");
        all.push(r);
    }
    // The bar is 36 points; its items (26 points) centre on it. The
    // kit's own items sit inside it, the panel clips them to it.
    let bar = egui::Rect::from_min_max(egui::pos2(0.0, 8.0), egui::pos2(width, bar_bottom - 1.0));
    for r in &all {
        assert!(r.center().y >= bar.top() && r.center().y <= bar.bottom(), "{r:?} leaves the bar {bar:?}");
        let shown = r.intersect(bar).height();
        assert!(shown >= r.height().min(bar.height()) - 0.5, "{r:?} shows only {shown} of its height in the bar {bar:?}");
        assert!(r.right() <= width, "{r:?} leaves the window");
    }
    for cell in ["New", "Save", "Undo", "Tools"] {
        let r = rect(&h, Role::Button, cell);
        assert!(r.top() >= bar_bottom - 1.0, "ribbon cell {cell} {r:?} must sit under the bar");
    }
}

fn rect(h: &H, role: Role, label: &str) -> egui::Rect {
    h.get_by_role_and_label(role, label).rect()
}

/// The start zone's rects in the revD order: File, the other menus, the
/// quick actions, Home, then the document tab (returned apart).
fn start_zone(h: &H) -> (Vec<egui::Rect>, egui::Rect) {
    let mut start = vec![rect(h, Role::Button, panes::FILE_MENU)];
    for m in panes::Menu::ALL.iter().filter(|m| **m != panes::Menu::File) {
        start.push(rect(h, Role::Button, &format!("{} menu", m.title())));
    }
    for q in &panes::QUICK {
        start.push(rect(h, Role::Button, q.name));
    }
    start.push(rect(h, Role::Button, super::super::home::HOME));
    let tab = rect(h, Role::Tab, &panes::document_name(&h.state().state));
    start.push(tab);
    (start, tab)
}

/// revD, left side: the name, the menus, then Save, Undo and Redo, then the
/// document tab. Home (a CamCraft function that revD does not show) sits
/// after the quick actions, before the tab.
#[test]
fn the_app_bar_left_side_follows_the_revd_order() {
    let mut h = shell_harness();
    h.set_size(egui::Vec2::new(1366.0, 768.0));
    h.run_steps(3);
    let (start, _) = start_zone(&h);
    for pair in start.windows(2) {
        assert!(pair[0].right() <= pair[1].left() + 1.0, "left side out of order: {:?} then {:?}; all {start:?}", pair[0], pair[1]);
    }
    let texts = bar_texts(&h);
    let name = texts.iter().find(|t| t.text == panes::NAME).expect("the painted app name");
    assert!(name.pos.x + name.width <= start[0].left() + 1.0, "the name {name:?} sits left of the File menu {:?}", start[0]);
    // The first menu is File and the quick actions are after the last menu.
    let last_menu = start[panes::Menu::ALL.len() - 1];
    let first_quick = rect(&h, Role::Button, panes::QUICK[0].name);
    assert!(last_menu.right() < first_quick.left(), "the quick actions come after the menus");
}

/// revD, right side: Help, then Settings at the edge. The CamCraft extras
/// (Donate, Feedback) sit left of them, the least prominent spot.
#[test]
fn the_app_bar_right_side_follows_the_revd_order() {
    let mut h = shell_harness();
    h.set_size(egui::Vec2::new(1366.0, 768.0));
    h.run_steps(3);
    let order = ["Donate", panes::HIDE_DONATE, panes::FEEDBACK, panes::HELP, super::super::settings_drop::SETTINGS];
    let rects: Vec<_> = order.iter().map(|b| rect(&h, Role::Button, b)).collect();
    for (pair, names) in rects.windows(2).zip(order.windows(2)) {
        assert!(pair[0].right() <= pair[1].left() + 1.0, "{} is not left of {}: {:?} {:?}", names[0], names[1], pair[0], pair[1]);
    }
    let width = h.ctx.content_rect().width();
    assert!(rects[4].right() > width - 24.0, "Settings sits at the right edge: {:?}", rects[4]);
}

/// One painted text of the bar: its text, top left, width and font size.
#[derive(Debug)]
struct Painted {
    text: String,
    pos: egui::Pos2,
    width: f32,
    size: f32,
}

/// Every text of the last frame that lies in the bar's rows.
fn bar_texts(h: &H) -> Vec<Painted> {
    fn walk(shape: &egui::Shape, out: &mut Vec<Painted>) {
        match shape {
            egui::Shape::Text(t) => out.push(Painted {
                text: t.galley.text().to_owned(),
                pos: t.pos,
                width: t.galley.size().x,
                size: t.galley.job.sections.first().map_or(0.0, |s| s.format.font_id.size),
            }),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for s in &h.output().shapes {
        walk(&s.shape, &mut out);
    }
    let bottom = 8.0 + panes::menu_bar_h(&theme::current());
    out.retain(|t| t.pos.y < bottom);
    out
}

/// revD: the menu titles are 13 point type, about 28 points apart (text to
/// text), the File title of the kit's button included.
#[test]
fn the_app_bar_menu_titles_are_13_pt_and_28_pt_apart() {
    let mut h = shell_harness();
    h.set_size(egui::Vec2::new(1366.0, 768.0));
    h.run_steps(3);
    let texts = bar_texts(&h);
    let titles: Vec<&Painted> = panes::Menu::ALL
        .iter()
        .map(|m| texts.iter().find(|t| t.text == m.title()).unwrap_or_else(|| panic!("{} is painted; painted {texts:?}", m.title())))
        .collect();
    for t in &titles {
        assert!((t.size - panes::MENU_TYPE).abs() < 0.01, "{} is {} pt, not {}: {t:?}", t.text, t.size, panes::MENU_TYPE);
    }
    for pair in titles.windows(2) {
        let gap = pair[1].pos.x - (pair[0].pos.x + pair[0].width);
        assert!((gap - panes::MENU_GAP).abs() <= 1.5, "{} to {} is {gap} pt apart, want {}", pair[0].text, pair[1].text, panes::MENU_GAP);
    }
}

/// revD: the document tab has a close ×. It runs the New command, so a
/// document with unsaved changes gets the Discard prompt first and keeps its
/// work until the answer.
#[test]
fn the_document_tab_has_a_close_button_that_asks_before_discarding() {
    let mut h = shell_harness();
    h.run_steps(3);
    let close = rect(&h, Role::Button, panes::CLOSE_TAB);
    let tab = rect(&h, Role::Tab, &panes::document_name(&h.state().state));
    assert!(tab.contains_rect(close), "the x {close:?} sits inside the tab {tab:?}");
    assert!(close.left() > tab.center().x, "the x sits at the right end of the tab");
    // An edit marks the document as changed: the x asks, and keeps the work.
    create_setup(&mut h);
    assert!(h.state().state.history.is_dirty());
    h.get_by_role_and_label(Role::Button, panes::CLOSE_TAB).click();
    h.run_steps(3);
    assert!(h.state().state.unsaved_prompt.is_some(), "the x of a changed document asks first");
    assert!(h.state().state.history.is_dirty(), "the x kept the unsaved work until the answer");
}

/// The × on a clean document leaves a clean new document, and a second ×
/// raises no Discard prompt. (A blank shell: the seeded shell generates
/// toolpaths in the background, which are edits.)
#[test]
fn the_tab_close_button_on_a_clean_document_leaves_a_clean_one() {
    let mut h = Harness::builder().with_size(egui::Vec2::new(1280.0, 720.0)).build_ui_state(frame, ShellUi::blank());
    h.run_steps(4);
    assert!(!h.state().state.history.is_dirty(), "the blank document starts clean");
    for round in 0..2 {
        let version = h.state().state.doc_version;
        h.get_by_role_and_label(Role::Button, panes::CLOSE_TAB).click();
        h.run_steps(4);
        assert!(h.state().state.doc_version > version, "round {round}: the x ran the New command");
        assert!(h.state().state.unsaved_prompt.is_none(), "round {round}: a clean document raises no Discard prompt");
        assert!(!h.state().state.history.is_dirty(), "round {round}: the new document is clean");
        assert!(h.query_by_role_and_label(Role::Tab, "Untitled").is_some(), "round {round}: the new document's tab shows");
    }
}

/// The controls that the bar's app row draws, each by the name of its button
/// when it is in the row, or of its row in the "More" menu.
fn row_controls() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = panes::Menu::ALL
        .iter()
        .filter(|m| **m != panes::Menu::File)
        .map(|m| (format!("{} menu", m.title()), m.title().to_owned()))
        .collect();
    v.extend(panes::QUICK.iter().map(|q| (q.name.to_owned(), q.name.to_owned())));
    v.push((super::super::home::HOME.to_owned(), super::super::home::HOME.to_owned()));
    v
}

/// At a narrow window each control after File is in the bar or in "More".
fn narrow_bar_keeps_every_control_reachable(width: f32) {
    let mut h = shell_harness();
    h.set_size(egui::Vec2::new(width, 768.0));
    h.run_steps(4);
    let bar_bottom = 8.0 + panes::menu_bar_h(&theme::current());
    let in_bar = |h: &H, label: &str| {
        h.query_all_by_role_and_label(Role::Button, label).any(|n| {
            let r = n.rect();
            r.top() < bar_bottom && r.right() <= width && r.left() >= 0.0
        })
    };
    let missing: Vec<(String, String)> = row_controls().into_iter().filter(|(bar, _)| !in_bar(&h, bar)).collect();
    if missing.is_empty() {
        assert!(width > 700.0, "at {width} px the row must overflow into More");
        return;
    }
    assert!(in_bar(&h, panes::MORE), "{width} px: {missing:?} are not in the bar and there is no More button");
    h.get_by_role_and_label(Role::Button, panes::MORE).click();
    h.run_steps(3);
    for (bar, row) in &missing {
        assert!(
            h.query_all_by_role_and_label(Role::Button, row).any(|n| n.rect().top() >= bar_bottom - 1.0),
            "{width} px: {bar:?} is neither in the bar nor in the More menu"
        );
    }
}

/// #5232: at 900 px each menu, quick action and Home stays reachable.
#[test]
fn the_app_bar_keeps_every_control_reachable_at_900_px() {
    narrow_bar_keeps_every_control_reachable(900.0);
}

/// #5232: at 700 px each menu, quick action and Home stays reachable.
#[test]
fn the_app_bar_keeps_every_control_reachable_at_700_px() {
    narrow_bar_keeps_every_control_reachable(700.0);
}

/// revD: the tab is a visible chip. Its fill, from the theme's inks, is
/// clearly off the bar's ground in the dark and the light theme, and the
/// bar paints a rect of that fill at the tab.
#[test]
fn the_document_tab_fill_shows_in_both_themes() {
    for t in [theme::Tokens::DARK, theme::Tokens::LIGHT] {
        let skin = theme::app_bar(&t);
        let (f, g) = (panes::tab_fill(&skin).to_array(), skin.fill.to_array());
        let off = (0..3).map(|i| f[i].abs_diff(g[i])).max().unwrap_or(0);
        assert!(off >= 16, "the tab fill {f:?} is within {off} levels of the bar {g:?}");
    }
    let mut h = shell_harness();
    h.run_steps(2);
    theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named("light".to_owned()));
    h.run_steps(4);
    let skin = theme::app_bar(&theme::current());
    let want = panes::tab_fill(&skin);
    let tab = rect(&h, Role::Tab, &panes::document_name(&h.state().state));
    fn walk(shape: &egui::Shape, want: egui::Color32, tab: egui::Rect) -> bool {
        match shape {
            egui::Shape::Rect(r) => r.fill == want && r.rect.intersects(tab),
            egui::Shape::Vec(v) => v.iter().any(|s| walk(s, want, tab)),
            _ => false,
        }
    }
    assert!(h.output().shapes.iter().any(|s| walk(&s.shape, want, tab)), "no rect of the fill {want:?} at the tab {tab:?} in the light theme");
}

/// #5232 review: the bar is the revD height of 36 points (the old menu
/// bar was 24), in both themes. #6191: the Boundary row of the 2D Contour
/// and 2D Pocket pages and their Generate button stay reachable at the
/// minimum window (1280 x 720), scroll allowed. Before, this test pinned
/// the row above the fold at 1366 x 768 (a "no scroll" pin).
#[test]
fn layout_window_app_bar_height_and_boundary_row() {
    for t in [theme::Tokens::DARK, theme::Tokens::LIGHT] {
        let old = (t.control_height + 4.0).max(t.font_row * 1.3 + 6.0).round();
        assert_eq!(panes::menu_bar_h(&t), old.max(36.0), "the app bar is the revD height of 36 points");
    }
    for pocket in [false, true] {
        let mut h = shell_harness();
        h.run_steps(3);
        if pocket {
            super::do_not_touch::seed_part_and_offset(&mut h.state_mut().state, camcraft_app::operation::OpType::Pocket);
        } else {
            crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
        }
        h.run_steps(4);
        boundary_row_reachable(&mut h);
    }
}

/// The workflow tabs sit under the bar; the Boundary row and Generate of
/// the open operation page are reachable in the Properties pane.
fn boundary_row_reachable(h: &mut H) {
    let bar_bottom = 8.0 + panes::menu_bar_h(&theme::current());
    // #5500: the workflow tabs sit under the bar.
    for tab in ["Setup", "Simulate"] {
        let r = h.get_by_role_and_label(Role::Tab, tab).rect();
        assert!(r.top() >= bar_bottom - 1.0, "ribbon tab {tab} {r:?} sits under the bar");
    }
    super::fit_rule::reachable_at_min_window(h, "operation page", super::fit_rule::Room::Leaf(Tab::Properties), &["Boundary", "Generate"]);
}
