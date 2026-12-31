//! The doors to a row, a page and an editor, one by one: each sets all of them, so
//! Delete takes the thing of the marked row; and a pick in the view never writes to an
//! operation of a setup that is not active. The random walks (`setup_page_walks`) mix
//! the doors; these are the sequences that a reader found.
//! Provenance: our own tests; no vendor material.

use camcraft_app::operation::OpParams;
use camcraft_app::{program_entry, setup};

use super::super::*;
use super::rows::{H, active, click, marked, st, there, window};
use crate::egui_app::issues_card::{self, rows::Fix};
use crate::state::{BoundaryPick, GeoPick, SetupPage};

fn stock_of(h: &H, name: &str) -> String {
    setup::stock_entity_name(&h.state().state.world, Some(name))
}

fn zero_of(h: &H, name: &str) -> String {
    setup::wcs_entity_name(&h.state().state.world, Some(name))
}

/// Run the item with these words of the menu of the setup row `name`.
fn setup_menu(h: &mut H, name: &str, label: &str) {
    use crate::egui_app::browser_tree::Leaf;
    let (_, leaves) = panes::browser_rows(&h.state().state);
    let ix = leaves.iter().position(|l| matches!(l, Leaf::Setup(s) if s == name)).expect("its row");
    let items = crate::egui_app::browser_menu::items(&h.state().state, &leaves, ix);
    let id = items.iter().find(|i| i.label == label).unwrap_or_else(|| panic!("no {label}")).id.clone();
    crate::egui_app::browser_menu::pick(&egui::Context::default(), st(h), &leaves, ix, &id);
    h.run_steps(4);
}

/// The way to a stock or a zero of another setup, with one of Setup1 picked before. The
/// marked row changes its setup, and what Delete takes goes with it.
#[test]
fn delete_follows_each_door_to_another_setup() {
    type Door = fn(&mut H);
    // "New setup with this stock and work zero" is no door of this kind since #9962: it opens the
    // page of the new setup (`new_setup_makes_the_setup_opens_its_page...`), not its stock or zero.
    let doors: [(&str, Door, &str); 4] = [
        ("Issues", |_| {}, "Setup2"),
        ("the radio", |h| crate::egui_app::browser_pane::focus(st(h), "Setup2"), "Setup2"),
        ("Make active", |h| setup_menu(h, "Setup2", "Make active"), "Setup2"),
        ("an agent", |h| {
            let s = st(h);
            s.history.execute(&s.world, camcraft_app::commands::ActivateSetup::new(&s.world, Some("Setup2")).expect("active"));
            s.doc_version += 1;
        }, "Setup2"),
    ];
    for (what, go, to) in doors {
        for (label, fix) in [("Work zero", Fix::SetWorkZero("Setup2".into())), ("Stock", Fix::ShowStockSource("Setup2".into()))] {
            let mut h = window();
            click(&mut h, &format!("Browser: {label}"), 0);
            let own = |h: &H, of: &str| if label == "Stock" { stock_of(h, of) } else { zero_of(h, of) };
            let first = own(&h, "Setup1");
            assert_eq!(h.state().state.selected_names(), [first.as_str()], "the input state");
            if what == "Issues" { issues_card::apply(st(&mut h), fix) } else { go(&mut h) }
            h.run_steps(4);
            let second = own(&h, to);
            assert_eq!((active(&h).as_deref(), marked(&h)), (Some(to), vec![label.to_owned()]), "{what}");
            assert_eq!(h.state().state.selected_names(), [second.as_str()], "{what}: {label}");
            h.key_press(egui::Key::Delete);
            h.run_steps(4);
            assert!(there(&h, &first) && !there(&h, &second), "{what}, {label}: {}", *h.state().state.status);
            // The undo brings it back, and it is the marked thing again.
            st(&mut h).pending.push_back(CommandKind::Undo);
            h.run_steps(4);
            assert_eq!(h.state().state.selected_names(), [second.as_str()], "{what}, undo: {label}");
        }
    }
}

/// A key and clicks that come in one frame: Delete takes what was marked at the press, and
/// the last click has the page and the active setup.
#[test]
fn a_key_and_two_clicks_in_one_frame_keep_their_order() {
    use crate::egui_app::browser_setup_props::Prop;
    use crate::egui_app::browser_tree::Leaf;
    let mut h = window();
    click(&mut h, "Browser: Work zero", 0);
    let (zero, stock) = (zero_of(&h, "Setup1"), stock_of(&h, "Setup1"));
    let s = st(&mut h);
    crate::actions::delete_selected(s);
    for setup in ["Setup2", "Setup1"] {
        crate::egui_app::browser_pane::click(s, Leaf::Prop(setup.into(), Prop::Stock));
    }
    h.run_steps(4);
    assert!(!there(&h, &zero) && there(&h, &stock), "{}", *h.state().state.status);
    assert_eq!((active(&h).as_deref(), marked(&h)), (Some("Setup1"), vec!["Stock".to_owned()]));
    assert_eq!(h.state().state.selected_names(), [stock.as_str()]);
}

/// A deleted profile leaves nothing picked: the row of the stock is not marked, and a
/// second Delete does not take the stock.
#[test]
fn a_second_delete_after_a_profile_does_not_take_the_stock() {
    let mut h = window();
    let dxf = "0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\nA\n90\n4\n70\n1\n10\n0\n20\n0\n10\n9\n20\n0\n10\n9\n20\n9\n10\n0\n20\n9\n0\nENDSEC\n0\nEOF\n";
    let source = crate::state::DxfSource::Bytes { name: "plate.dxf".into(), data: std::sync::Arc::from(dxf.as_bytes()) };
    st(&mut h).run(CommandKind::ImportDxf { source, units: Some(camcraft_app::units::Unit::Millimeters) });
    h.run_steps(3);
    click(&mut h, "Browser: plate", 0);
    assert_eq!((h.state().state.pane_target(), marked(&h)), (UiTarget::Stock, vec!["plate".to_owned()]), "the input state");
    let stock = stock_of(&h, "Setup1");
    for _ in 0..2 {
        h.key_press(egui::Key::Delete);
        h.run_steps(4);
        assert!(!there(&h, "plate") && there(&h, &stock), "{}", *h.state().state.status);
        assert_eq!(marked(&h), ["Setup1"]);
    }
}

/// The page of a body and the rename of an operation, from Issues and from a menu, take
/// the pick of the operation that was open along.
#[test]
fn a_page_that_opens_from_a_menu_or_from_issues_has_its_thing_picked() {
    let mut h = window();
    issues_card::apply(st(&mut h), Fix::ShowModel("Block".into()));
    h.run_steps(3);
    assert_eq!((h.state().state.selected_names(), marked(&h)), (vec!["Block".to_owned()], vec!["Block".to_owned()]));
    browser_kit_menus::pick_op(st(&mut h), "Contour1", "Rename");
    h.run_steps(3);
    assert_eq!(h.state().state.selected_names(), ["Contour1"]);
    assert_eq!(h.state().state.open_operation(), Some("Contour1"));
}

/// The page of another project does not stay open over the new one.
#[test]
fn a_project_that_opens_starts_with_no_page_of_the_old_one() {
    let mut s = ShellUi::fresh().state;
    s.run(CommandKind::NewDocument);
    crate::actions::target(&mut s, UiTarget::Stock);
    let text = camcraft_app::project::save_text(&ShellUi::seeded().state.world).expect("saved");
    s.adopt_loaded_document(camcraft_app::project::load_document_text(&text).expect("it opens"));
    assert_eq!((s.pane_target(), s.selected_names()), (UiTarget::None, Vec::new()));
}

/// "Mark ... as fixture" is in the "Add workholding" menu while a body is picked: the row of the
/// other setup keeps the pick, and both rows are marked, as Delete acts on the body.
#[test]
fn a_picked_body_can_be_marked_as_a_fixture_of_another_setup() {
    let mut h = window();
    click(&mut h, "Browser: Block", 0);
    click(&mut h, "Browser: Fixtures", 1);
    assert_eq!(active(&h).as_deref(), Some("Setup2"));
    assert_eq!(marked(&h), ["Fixtures", "Block"]);
    h.get_by_label(crate::egui_app::fixtures_page::ADD).scroll_to_me();
    h.run_steps(3);
    crate::egui_app::fixture_menu_util::add(&mut h, "Mark Block as fixture");
    let w = &h.state().state.world;
    assert_eq!(camcraft_app::fixture::tagged(w, Some("Setup2")).into_iter().map(|(n, _)| n).collect::<Vec<_>>(), ["Block"]);
    // An operation is no body: the row lets it go.
    let mut h = window();
    click(&mut h, "Browser: Fixtures", 1);
    assert!(h.state().state.selected_names().is_empty());
}

/// "Model origin is right" for Setup2 while an operation of Setup1 is open: the zero is
/// the one of Setup2, and its page is open, not the editor of the operation.
#[test]
fn the_answer_of_a_work_zero_goes_to_its_own_setup() {
    let mut h = window();
    let (one, two) = (zero_of(&h, "Setup1"), zero_of(&h, "Setup2"));
    st(&mut h).run(CommandKind::DeleteByName(two.clone()));
    st(&mut h).run(CommandKind::SetWcs { pos: [4.0, 5.0, 6.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    crate::actions::target(st(&mut h), UiTarget::Operation("Contour1".into()));
    h.run_steps(3);
    let at = |h: &H, n: &str| model::find_by_name(&h.state().state.world, n).and_then(|e| model::transform_of(&h.state().state.world, &e)).map(|l| [l.pos.x, l.pos.y, l.pos.z]);
    issues_card::apply(st(&mut h), Fix::KeepModelOrigin("Setup2".into()));
    h.run_steps(4);
    assert_eq!((at(&h, &one), at(&h, &two)), (Some([4.0, 5.0, 6.0]), Some([0.0; 3])), "{}", *h.state().state.status);
    assert_eq!((h.state().state.pane_target(), h.state().state.open_operation()), (UiTarget::Wcs, None));
    assert_eq!(h.state().state.selected_names(), [two.as_str()]);
    // On the page of the setup itself the page stays as it is.
    st(&mut h).run(CommandKind::DeleteByName(two));
    crate::actions::target(st(&mut h), UiTarget::SetupNode("Setup2".into(), SetupPage::Settings));
    issues_card::apply(st(&mut h), Fix::KeepModelOrigin("Setup2".into()));
    h.run_steps(4);
    assert_eq!(h.state().state.pane_target(), UiTarget::SetupNode("Setup2".into(), SetupPage::Settings));
}

/// The place in the view of a corner of the stock of the active setup, a little inside.
fn aim(h: &H) -> [f32; 2] {
    let s = &h.state().state;
    let b = model::stock_world_aabb_for(&s.world, setup::active(&s.world).as_deref()).expect("a stock");
    let ([x0, y0], [x1, y1]) = s.viewport_rect;
    let (w, high) = (x1 - x0, y1 - y0);
    let uv = interact::project_uv(&s.cam.mvp(f64::from(w / high)), [b.max.x - 3.0, b.max.y - 3.0, b.max.z]).expect("on the screen");
    [x0 + uv[0] * w, y0 + uv[1] * high]
}

/// Each way of a click in the view to the open operation: it writes when the setup of the
/// operation is active, and is refused by name when another one is.
#[test]
fn a_pick_never_writes_to_an_operation_of_another_setup() {
    type Way = fn(&mut State, [f32; 2]);
    let click = |s: &mut State, at: [f32; 2]| interact::pick_at(s, at, interact::Mods::default());
    let ways: [(&str, usize, Way, Way); 6] = [
        ("start point", crate::egui_app::op_tabs::SEC_LEADS, |s, _| crate::start_exit_pick::arm(s, crate::start_exit_pick::StartExitRole::Start), |s, at| interact::pick_at(s, at, interact::Mods::default())),
        ("boundary", crate::egui_app::op_tabs::SEC_GEO, |s, _| crate::pick_collectors::arm_boundary(s, BoundaryPick::Include), |s, at| interact::pick_at(s, at, interact::Mods::default())),
        ("face", crate::egui_app::op_tabs::SEC_GEO, |s, _| s.geo_pick = GeoPick::Face, |s, at| interact::pick_at(s, at, interact::Mods::default())),
        ("face with the add key", crate::egui_app::op_tabs::SEC_GEO, |s, _| s.geo_pick = GeoPick::Face, |s, at| interact::pick_at(s, at, interact::Mods { command: true, ..Default::default() })),
        ("box", crate::egui_app::op_tabs::SEC_GEO, |s, _| s.geo_pick = GeoPick::Edge, |s, at| crate::box_pick::finish(s, [[at[0] - 200.0, at[1] - 200.0], [at[0] + 200.0, at[1] + 200.0]])),
        ("select all", crate::egui_app::op_tabs::SEC_GEO, |s, _| s.geo_pick = GeoPick::Edge, |s, _| crate::geo_pick_toggle::select_all(s)),
    ];
    let mut wrote = 0;
    for (what, sec, arm, go) in ways {
        for other in [false, true] {
            let mut h = window();
            // The operation of Setup1 is open; the radio makes Setup2 active over it.
            if other {
                crate::egui_app::browser_pane::focus(st(&mut h), "Setup2");
                h.run_steps(4);
            }
            let s = st(&mut h);
            s.geo_pick = GeoPick::Model;
            s.op_tab = sec;
            s.op_groups.show_only(s.op_ui.params.kind(), sec);
            let at = aim(&h);
            let s = st(&mut h);
            assert_eq!(s.open_operation(), Some("Contour1"), "the input state");
            arm(s, at);
            let look = |s: &State| (s.op_ui.params.clone(), s.pending.len(), model::operation_of(&s.world, &model::find_by_name(&s.world, "Contour1").expect("there")).map(|op| op.src));
            let before = look(s);
            go(s, at);
            if other {
                assert_eq!(look(s), before, "{what}: {}", *s.status);
                assert!(s.status.contains("is an operation of Setup1, and Setup2 is the active setup"), "{what}: {}", *s.status);
            } else {
                assert!(!s.status.contains("active setup"), "{what}: {}", *s.status);
                wrote += usize::from(look(s) != before);
            }
        }
    }
    assert!(wrote >= 4, "the clicks hit the part when the setup is active: {wrote}");
    // Measure reads only, and a click on a whole body picks it, whichever setup is active.
    let mut h = window();
    crate::egui_app::browser_pane::focus(st(&mut h), "Setup2");
    h.run_steps(4);
    let at = aim(&h);
    let s = st(&mut h);
    crate::measure_pick::arm(s);
    click(s, at);
    assert!(!s.status.contains("active setup"), "{}", *s.status);
}

/// The two sequences of the reader, with clicks: the copy of an operation of Setup1 while
/// an operation of Setup2 is marked, and the answer of a work zero.
#[test]
fn no_door_leaves_an_editor_over_another_setup_that_takes_a_pick() {
    let start = |s: &State| if let OpParams::Contour { picks, .. } = &s.op_ui.params { picks.start.clone() } else { Vec::new() };
    let pick = |h: &mut H| {
        let at = aim(h);
        let s = st(h);
        s.op_tab = crate::egui_app::op_tabs::SEC_LEADS;
        s.op_groups.show_only(s.op_ui.params.kind(), s.op_tab);
        crate::start_exit_pick::arm(s, crate::start_exit_pick::StartExitRole::Start);
        interact::pick_at(s, at, interact::Mods::default());
    };
    let mut h = window();
    st(&mut h).copy_operation("Contour1");
    st(&mut h).paste_operation_into(Some("Setup2"));
    h.run_steps(3);
    assert_eq!(h.state().state.open_operation(), Some("Contour1 Copy"), "over Setup1, which is active");
    st(&mut h).op_groups.show_only(camcraft_app::operation::OpType::Contour, crate::egui_app::op_tabs::SEC_GEO);
    h.run_steps(3);
    assert!(h.query_by_label_contains("is an operation of Setup2, and Setup1 is the active setup").is_some(), "the page says it before the click");
    pick(&mut h);
    assert!(start(&h.state().state).is_empty(), "{}", *h.state().state.status);
    st(&mut h).paste_operation();
    h.run_steps(3);
    let w = &h.state().state.world;
    let own = model::find_by_name(w, "Contour1 Copy 2").and_then(|e| program_entry::effective_setup(w, &e));
    assert_eq!((own.as_deref(), active(&h).as_deref()), (Some("Setup1"), Some("Setup1")));
    pick(&mut h);
    assert_eq!(start(&h.state().state).len(), 1, "its own setup is active: {}", *h.state().state.status);
}

/// Copy says why a managed probe has no copy; Duplicate says the same words.
#[test]
fn duplicate_says_why_it_makes_no_copy() {
    let mut h = window();
    let (name, tool) = camcraft_app::tools::catalog().into_iter().find(|(_, t)| t.kind == camcraft_app::tools::ToolKind::Probe).expect("a probe in the catalog");
    st(&mut h).run(CommandKind::AddTool { name: name.to_owned(), tool });
    st(&mut h).run(CommandKind::SetSetupProbeWorkOffset { setup: Some("Setup1".into()), enabled: true });
    let w = &h.state().state.world;
    let probe = model::named_entities(w).into_iter().find(|(_, e)| model::is_operation(w, e) && model::operation_meta_of(w, e).setup_work_offset_probe).map(|(n, _)| n).expect("the probe");
    st(&mut h).copy_operation(&probe);
    let why = h.state().state.status.to_string();
    assert!(why.contains("is managed by Setup"), "{why}");
    *st(&mut h).status = String::new();
    let (steps, kept) = (h.state().state.history.done_len(), h.state().state.operation_clipboard.is_some());
    browser_kit_menus::pick_op(st(&mut h), &probe, "Duplicate");
    assert_eq!(*h.state().state.status, why);
    h.run_steps(3);
    assert_eq!((h.state().state.history.done_len(), h.state().state.operation_clipboard.is_some()), (steps, kept));
}

/// The folds are of one setup of one project: "Advanced" of Setup1 is not open on the page
/// of Setup2, and a later setup with the name of a folded one starts open.
#[test]
fn folds_do_not_go_to_another_setup_or_project() {
    use crate::setup_groups::HomeGroup;
    let mut h = window();
    st(&mut h).setup_groups.all_more = false;
    click(&mut h, "Browser: Stock", 0);
    st(&mut h).setup_groups.toggle_more(HomeGroup::Stock);
    h.run_steps(2);
    click(&mut h, "Browser: Stock", 1);
    assert!(!h.state().state.setup_groups.more_open(HomeGroup::Stock), "Setup2");
    click(&mut h, "Browser: Stock", 0);
    assert!(h.state().state.setup_groups.more_open(HomeGroup::Stock), "Setup1 has it still");
    let s = st(&mut h);
    s.set_setup_open("Setup2", false);
    s.run(CommandKind::DeleteSetup("Setup2".into()));
    s.run(CommandKind::CreateSetup { name: Some("Setup2".into()), datum_from: None });
    assert!(s.setup_open("Setup2"), "a new setup with the old name");
    s.set_setup_open("Setup1", false);
    let text = camcraft_app::project::save_text(&s.world).expect("saved");
    let mut blank = ShellUi::fresh().state;
    blank.set_setup_open("Setup1", false);
    blank.adopt_loaded_document(camcraft_app::project::load_document_text(&text).expect("it opens"));
    assert!(blank.setup_open("Setup1"), "another project in the same tab");
}
