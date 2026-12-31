//! #3895 (U4 of #3663): the assembly group of the tool library window -
//! a holder pick, its gauge length and projection (the stick-out) are the
//! window's own draft and land only through Apply holder, as ONE undoable
//! `SetToolBody::library`; the preview draws the draft holder with its
//! stick-out and gauge; a shank the holder cannot take is warned by name
//! before the click and refused by name on it; a change of the stored
//! tool's length re-seeds the projection draft only (#808 item 2), never
//! the stored `HolderRef`; the window's holder draft and the shape
//! window's stay apart. #3930: the folded Body section imports and places
//! a body from the window's own body draft; Apply body is one
//! `SetToolBody`, and the shape window's body draft is not touched.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::egui_app::tool_holder_picker, ui::state.
//! Provenance: our own structural tests over the AccessKit tree and the
//! command history; no HSMWorks material involved.

use camcraft_app::holder_library::HolderRef;

use super::tool_library_editor::{H, click_window_button, draft, library_window, open_in_window, tool, two_tools};
use super::*;
use crate::egui_app::tool_library_dialog::assembly_group::{BODY, HEADING};
use crate::egui_app::tool_library_dialog::model as preview_model;
use crate::state::{ErrorScope, ToolProfileUi};

// #6300: the window's reasons are rows of the Issues card.
#[path = "tool_library_reasons.rs"]
pub(super) mod reasons;

/// A 6 mm end mill on an 8 mm shank (flutes 15, shank 40: stickout 55).
const TOOL: &str = "EM-0600-4FL";

pub(super) fn window() -> H {
    let mut h = shell_harness();
    h.run_steps(2);
    open_in_window(&mut h, TOOL);
    h
}

/// #3930: a tall shell with `name` open in the window, so the whole Tool
/// tab (the assembly group and the Body section) is in view (2400 high
/// since #5962: the kit's form rows are 28 pt).
pub(super) fn tall_window(name: &str) -> H {
    let mut h = Harness::builder().with_size(egui::vec2(1280.0, 2400.0)).build_ui_state(super::frame, ShellUi::seeded());
    h.run_steps(2);
    open_in_window(&mut h, name);
    super::tool_library_editor::show_section(&mut h, crate::state::ToolSection::Holder);
    h
}

/// #3930: unfold the window's Body section.
pub(super) fn open_body(h: &mut H) {
    library_window(h).get_by_label(BODY).scroll_to_me();
    h.run_steps(10);
    library_window(h).get_by_label(BODY).click();
    h.run_steps(3);
}

/// #3930: the window's body draft (the editor must be open).
pub(super) fn body(h: &mut H) -> &mut crate::state::ToolBodyUi {
    match h.state_mut().state.tool_library.as_mut().and_then(|v| v.editor.as_mut()) {
        Some(e) => &mut e.body,
        None => panic!("no tool is open in the tool library window"),
    }
}

/// The window's holder draft (the editor must be open).
pub(super) fn holder(h: &mut H) -> &mut ToolProfileUi {
    match h.state_mut().state.tool_library.as_mut().and_then(|v| v.editor.as_mut()) {
        Some(e) => &mut e.holder,
        None => panic!("no tool is open in the tool library window"),
    }
}

/// Pick `entry` in the window's holder draft, as its picker does.
pub(super) fn pick(h: &mut H, entry: &str) {
    h.state_mut().state.with_library_draft(|st, _| st.pick_library_holder(entry));
    h.run_steps(2);
}

/// "Apply holder" of the window (its own draft and tool).
pub(super) fn apply_holder(h: &mut H) {
    h.state_mut().state.with_library_draft(|st, _| st.queue_apply_tool_holder());
    h.run_steps(3);
}

pub(super) fn reference(h: &H, name: &str) -> Option<HolderRef> {
    let st = &h.state().state;
    model::find_by_name(&st.world, name)
        .and_then(|e| camcraft_app::tool_body::body_of(&st.world, &e))
        .and_then(|b| b.library)
}

pub(super) fn shows(h: &H, text: &str) -> bool {
    library_window(h).query_all_by_label_contains(text).next().is_some()
}

fn last() -> std::rc::Rc<preview_model::ToolModel> {
    preview_model::last().unwrap_or_else(|| panic!("the preview built no model"))
}

/// The pick, the gauge length and the stick-out are a draft: the preview
/// draws them, nothing is stored. Apply holder lands them as one undo
/// step, and one undo takes the holder away again.
#[test]
fn apply_holder_is_one_set_tool_body() {
    let mut h = window();
    assert!(shows(&h, HEADING), "the Tool tab has the assembly group");
    assert!(!shows(&h, "Apply holder"), "one Apply for the whole tool (#8275)");
    let done = h.state().state.history.done_len();
    pick(&mut h, "BT30 ER20");
    let d = holder(&mut h).clone();
    assert_eq!((d.library.as_deref(), d.gauge, d.projection), (Some("BT30 ER20"), 60.0, 55.0), "entry gauge, tool stickout");
    holder(&mut h).projection = 50.0;
    h.run_steps(2);
    assert!(shows(&h, "= 60 mm of the holder + 50 mm stick-out."), "the group shows the total and its sum");
    let dims = last().dims;
    assert!((dims.stick_out - 50.0).abs() < 1e-6, "the preview's stick-out is the draft projection: {dims:?}");
    assert!((dims.gauge - 110.0).abs() < 1e-6, "the preview's gauge is projection plus gauge length: {dims:?}");
    assert_eq!(reference(&h, TOOL), None, "a draft stores nothing");
    assert_eq!(h.state().state.history.done_len(), done, "a draft is no undo step");
    apply_holder(&mut h);
    let want = HolderRef { entry: "BT30 ER20".into(), gauge_len: 60.0, projection: 50.0 };
    assert_eq!(reference(&h, TOOL), Some(want), "status: {}", h.state().state.status);
    assert_eq!(h.state().state.history.done_len(), done + 1, "Apply holder is one undo step");
    assert_eq!(h.state().state.tool_profile_ui.library, None, "the Properties holder draft is not touched");
    crate::actions::undo(&mut h.state_mut().state);
    h.run_steps(2);
    assert_eq!(reference(&h, TOOL), None, "one undo takes the holder away");
}

/// A Weldon bore of another size is warned in the window before the
/// click, and Apply holder is refused by name; nothing lands.
#[test]
fn a_shank_the_holder_cannot_take_is_warned() {
    let mut h = window();
    let done = h.state().state.history.done_len();
    pick(&mut h, "BT30 Weldon 12 mm");
    assert!(reasons::posted_has(&h, "does not fit"), "the word's hover text names the shank it cannot take");
    assert!(!shows(&h, "does not fit"), "the group prints no reason");
    apply_holder(&mut h);
    assert_eq!(reference(&h, TOOL), None, "nothing lands");
    assert_eq!(h.state().state.history.done_len(), done, "a refusal is no undo step");
    let err = h.state().state.error_for(ErrorScope::Tool).unwrap_or_default().to_owned();
    assert!(err.contains("holder not set") && err.contains("does not fit"), "refused by name: {err}");
    assert!(reasons::row_has(&h, "holder not set"), "the refusal is an Issues row");
    assert!(!shows(&h, "holder not set"), "the window prints no reason");
}

/// A stick-out the holder cannot stand (the nose in the flutes) is named
/// before the click, by the same checks as Apply holder.
#[test]
fn a_projection_in_the_flutes_is_named_before_apply() {
    let mut h = window();
    pick(&mut h, "ER20 chuck");
    holder(&mut h).projection = 5.0;
    h.run_steps(2);
    let err = last().holder_err.clone().unwrap_or_default();
    assert!(err.contains("reaches into the flutes"), "the preview names the refusal: {err:?}");
    assert!(reasons::posted_has(&h, "Apply refuses this holder"), "the hover text shows it");
}

/// #8275: the one Apply lands the numbers first, so a holder is judged against
/// the numbers of the draft. Short draft flutes (5 mm, stored 15 mm) take a
/// 10 mm stick-out; both land in one undo step.
#[test]
fn the_holder_is_judged_on_the_numbers_that_land_with_it() {
    let mut h = window();
    assert_eq!(tool(&h, TOOL).flute_len, 15.0, "the stored flutes");
    draft(&mut h).flute_len = 5.0;
    pick(&mut h, "ER20 chuck");
    holder(&mut h).projection = 10.0;
    h.run_steps(2);
    assert_eq!(last().holder_err, None);
    let done = h.state().state.history.done_len();
    click_window_button(&mut h, "Apply");
    h.run_steps(2);
    assert_eq!(tool(&h, TOOL).flute_len, 5.0, "{}", h.state().state.status);
    assert_eq!(reference(&h, TOOL).map(|r| r.projection), Some(10.0));
    assert_eq!(h.state().state.history.done_len(), done + 1, "one Apply is one undo step");
    crate::actions::undo(&mut h.state_mut().state);
    h.run_steps(2);
    assert_eq!((tool(&h, TOOL).flute_len, reference(&h, TOOL)), (15.0, None), "one undo takes both back");
}

/// The reverse: long draft flutes (25 mm) refuse a 20 mm stick-out. Nothing
/// lands, not the flutes either, and both drafts stay for correction.
#[test]
fn a_refused_holder_lands_nothing_and_keeps_every_draft() {
    let mut h = window();
    draft(&mut h).flute_len = 25.0;
    pick(&mut h, "ER20 chuck");
    holder(&mut h).projection = 20.0;
    h.run_steps(2);
    assert!(last().holder_err.as_deref().is_some_and(|e| e.contains("reaches into the flutes")), "{:?}", last().holder_err);
    assert!(reasons::posted_has(&h, "Apply refuses this holder"), "said before the click");
    let done = h.state().state.history.done_len();
    click_window_button(&mut h, "Apply");
    h.run_steps(3);
    assert_eq!((tool(&h, TOOL).flute_len, reference(&h, TOOL)), (15.0, None), "no half of the edit lands");
    assert_eq!(h.state().state.history.done_len(), done);
    assert_eq!(draft(&mut h).flute_len, 25.0, "the typed flutes stay");
    let d = holder(&mut h).clone();
    assert_eq!((d.library.as_deref(), d.projection), (Some("ER20 chuck"), 20.0), "and the holder");
}

/// #8275, as the user did it: pick a holder, Apply, close, open again; then
/// save the project and load it.
#[test]
fn a_picked_holder_is_there_after_apply_close_open_save_and_load() {
    use crate::egui_app::tool_library_dialog::frame;
    let mut h = window();
    pick(&mut h, "BT30 ER20");
    click_window_button(&mut h, frame::APPLY);
    h.run_steps(2);
    let want = HolderRef { entry: "BT30 ER20".into(), gauge_len: 60.0, projection: 55.0 };
    assert_eq!(reference(&h, TOOL).as_ref(), Some(&want), "{}", h.state().state.status);
    click_window_button(&mut h, frame::CLOSE_EDITOR);
    h.state_mut().state.close_tool_library();
    h.run_steps(2);
    super::tool_library_editor::open_in_window(&mut h, TOOL);
    assert_eq!(holder(&mut h).library.as_deref(), Some("BT30 ER20"), "the editor shows it again");
    let text = camcraft_app::project::save_text(&h.state().state.world).expect("saved");
    let world = camcraft_app::world::new_world();
    camcraft_app::project::open_noted(&world, &text).expect("loaded");
    let loaded = model::find_by_name(&world, TOOL).and_then(|e| camcraft_app::tool_body::body_of(&world, &e)).and_then(|b| b.library);
    assert_eq!(loaded, Some(want), "the project keeps it");
}

/// #8275: no Apply at all. Each way out lands the holder; a second pick on a
/// tool that has a holder does too.
#[test]
fn no_way_out_of_the_editor_loses_a_picked_holder() {
    use crate::egui_app::tool_library_dialog::frame;
    for way in [frame::BACK, frame::CLOSE_WINDOW] {
        let mut h = window();
        for entry in ["BT30 ER20", "ER20 chuck"] {
            super::tool_library_editor::open_in_window(&mut h, TOOL);
            pick(&mut h, entry);
            if way == frame::CLOSE_WINDOW {
                library_window(&h).get_all_by_label(way).min_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).expect("the title row's close").click();
                h.run_steps(3);
            } else {
                click_window_button(&mut h, way);
            }
            h.run_steps(3);
            assert_eq!(reference(&h, TOOL).map(|r| r.entry).as_deref(), Some(entry), "{way}: {}", h.state().state.status);
        }
    }
}

/// An undone holder stays undone: leaving the editor does not bring it back.
#[test]
fn an_undone_holder_is_not_applied_again() {
    use crate::egui_app::tool_library_dialog::frame;
    let mut h = window();
    pick(&mut h, "BT30 ER20");
    click_window_button(&mut h, frame::APPLY);
    h.run_steps(2);
    crate::actions::undo(&mut h.state_mut().state);
    h.run_steps(3);
    assert_eq!((reference(&h, TOOL), holder(&mut h).library.clone()), (None, None), "the draft follows the undo");
    click_window_button(&mut h, frame::CLOSE_EDITOR);
    h.run_steps(3);
    assert_eq!(reference(&h, TOOL), None);
}

/// #8277: the stick-out always shows with what to measure, and the example of
/// the user's question; lengths that do not agree are said.
#[test]
fn the_lengths_say_what_to_measure() {
    use crate::egui_app::tool_holder_picker::{EXAMPLE, STICK_OUT, STICK_OUT_HINT};
    let mut h = window();
    for text in ["Shank outside the holder", STICK_OUT, STICK_OUT_HINT, EXAMPLE, "55.000 mm"] {
        assert!(shows(&h, text), "without a library holder: {text:?}");
    }
    for part in ["80 mm", "20 mm flutes", "30 mm deep", "stick-out 50"] {
        assert!(EXAMPLE.contains(part), "{part}");
    }
    pick(&mut h, "ER20 chuck");
    draft(&mut h).flute_len = 20.0;
    draft(&mut h).shank_len = 30.0;
    holder(&mut h).projection = 50.0;
    h.run_steps(2);
    assert!(!shows(&h, "the shank outside the holder is then"), "20 + 30 = 50 agrees");
    let d = last().dims;
    assert_eq!((d.flute_len, d.shank_len, d.stick_out), (20.0, 30.0, 50.0), "the drawing has the three lengths");
    draft(&mut h).shank_len = 60.0;
    h.run_steps(2);
    assert!(shows(&h, "the shank outside the holder is then 30.000 mm"), "the clamped part was typed too");
}

/// The tool gets longer in the form: the stick-out follows and says so; the
/// stored `HolderRef` keeps its projection until the one Apply stores both.
#[test]
fn a_tool_length_change_moves_the_projection_in_the_same_apply() {
    let mut h = window();
    pick(&mut h, "ER20 chuck");
    apply_holder(&mut h);
    let stored = reference(&h, TOOL).map(|r| r.projection);
    assert_eq!(stored, Some(55.0), "status: {}", h.state().state.status);
    assert!(!shows(&h, "follows the length"), "no length change yet");
    let shank = tool(&h, TOOL).shank_len;
    draft(&mut h).shank_len = shank + 10.0;
    h.run_steps(2);
    assert_eq!(holder(&mut h).projection, 65.0, "the draft follows the new length");
    assert!(shows(&h, "The stick-out follows the length: 65.000 mm."), "and says so");
    assert_eq!(reference(&h, TOOL).map(|r| r.projection), Some(55.0), "the stored HolderRef does not change by itself");
    click_window_button(&mut h, "Apply");
    h.run_steps(2);
    assert_eq!(tool(&h, TOOL).shank_len, shank + 10.0, "the tool is longer: {}", h.state().state.status);
    assert_eq!(reference(&h, TOOL).map(|r| r.projection), Some(65.0), "Apply stores both");
    assert!(!shows(&h, "follows the length"), "nothing is left to follow");
}

/// Properties' shape window shows one tool and the library window
/// another; each keeps its own holder pick over frames.
#[test]
fn the_window_holder_draft_and_the_shape_window_do_not_mix() {
    let mut h = shell_harness();
    h.run_steps(2);
    let (a, b) = two_tools(&mut h);
    crate::actions::target(&mut h.state_mut().state, UiTarget::Tool(a.clone()));
    h.run_steps(2);
    crate::actions::open_tool_shape_editor(&mut h.state_mut().state, &a);
    h.run_steps(3);
    h.state_mut().state.pick_library_holder("BT30 ER20");
    open_in_window(&mut h, &b);
    pick(&mut h, "ER20 chuck");
    h.run_steps(4);
    let props = h.state().state.tool_profile_ui.clone();
    assert_eq!((props.tool.as_str(), props.library.as_deref()), (a.as_str(), Some("BT30 ER20")), "the shape window keeps its pick");
    assert_eq!(holder(&mut h).library.as_deref(), Some("ER20 chuck"), "the window keeps its pick");
}

/// #3930: the Body section imports into the window's own body draft. The
/// draft stores nothing; Apply body lands it as one `SetToolBody`, one
/// undo takes it off, and the shape window's body draft is not touched.
#[test]
fn the_body_section_imports_into_the_window_draft_only() {
    let mut h = tall_window(TOOL);
    assert!(!shows(&h, "Import body…"), "the Body section is folded");
    open_body(&mut h);
    for label in ["Holder diameter", "Holder length", "Import body…", "Clear body"] {
        assert!(shows(&h, label), "the Body section shows {label:?}");
    }
    let path = super::tool_body::temp_stl("window");
    super::tool_body::prism_stl(&path, 15.0, 0.0, 30.0, 24);
    let top = super::tool_body::shank_top(&h.state().state);
    h.state_mut().state.with_library_draft(|st, _| {
        st.import_tool_body_from(&path);
        st.tool_body_ui.offset = top;
    });
    h.run_steps(2);
    assert_eq!(body(&mut h).source, "holder.stl", "the window's draft holds the import");
    assert!(h.state().state.tool_body_ui.facets.is_empty(), "the shape window's body draft is not touched");
    let body_of = |h: &H| {
        let st = &h.state().state;
        model::find_by_name(&st.world, TOOL)
            .and_then(|e| camcraft_app::tool_body::body_of(&st.world, &e))
            .map(|b| b.source)
    };
    assert_eq!(body_of(&h), None, "a draft stores nothing");
    assert!(shows(&h, "Pick tip") && shows(&h, "Pick axis"), "the placement picks stand in the window");
    let done = h.state().state.history.done_len();
    click_window_button(&mut h, "Apply body");
    assert_eq!(body_of(&h).as_deref(), Some("holder.stl"), "status: {}", h.state().state.status);
    assert_eq!(h.state().state.history.done_len(), done + 1, "Apply body is one undo step");
    crate::actions::undo(&mut h.state_mut().state);
    h.run_steps(2);
    assert_eq!(body_of(&h), None, "one undo takes the body off");
    let _ = std::fs::remove_dir_all(path.parent().unwrap_or(std::path::Path::new(".")));
}

/// #3930: a turning tool takes no library holder, so the window shows no
/// picker; its Body section is where the holder is imported and placed
/// (the lathe frame), as in the tool shape window.
#[test]
fn a_turning_tool_has_the_body_section_and_no_holder_pick() {
    const INSERT: &str = "TN-1600-0R8";
    let mut h = Harness::builder().with_size(egui::vec2(1280.0, 2400.0)).build_ui_state(super::frame, ShellUi::seeded());
    h.run_steps(2);
    super::rack(&mut h.state_mut().state, &[INSERT]);
    h.run_steps(2);
    open_in_window(&mut h, INSERT);
    assert!(shows(&h, HEADING), "the group heading stands");
    assert!(!shows(&h, "Apply holder"), "a turning tool has no holder pick");
    assert!(shows(&h, "import its holder in the Body section"), "the group says where the holder goes");
    open_body(&mut h);
    assert!(shows(&h, "Import body…"), "Import body… stands in the window's Body section");
    assert!(shows(&h, "the holder is not checked for collisions"), "a bare turning tool says so");
}
