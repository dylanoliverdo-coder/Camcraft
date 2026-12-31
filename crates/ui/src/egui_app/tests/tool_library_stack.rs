//! #3898 follow-up (U7 of #3663): the component stack group by clicks -
//! the "Add component" combo box builds a stack and "Apply stack" lands
//! it in one undo step; the group shows the resolver's gauge length,
//! cutting diameter and corner radius for the shown stack, or its
//! refusal; "Swap" offers only the parts with which the stack still
//! resolves and lands the new stack in one undo step; a still frame
//! builds no stack view; and "Show compatible parts" on a built-in tool
//! lists the built-in ER collets of its shank.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own structural tests over the AccessKit tree and the
//! command history; no HSMWorks material involved.

use camcraft_app::schema::AssemblyLink;
use camcraft_app::tool_assembly as ta;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use super::tool_library_components::{A, INSERT, done, lib_dir, open_library, pick, redo, shell, shop, shows, undo};
use super::tool_library_editor::{H, click_window_button, library_window, open_in_window, tool};
use crate::egui_app::tool_library_dialog::{components, stack};

fn assembly(h: &H, name: &str) -> Option<Vec<AssemblyLink>> {
    let w = &h.state().state.world;
    camcraft_app::model::find_by_name(w, name).and_then(|e| ta::assembly_of(w, &e)).map(|a| a.0)
}

fn ids(links: &[AssemblyLink]) -> Vec<&str> {
    links.iter().map(|l| l.component.as_str()).collect()
}

/// The draft links of the stack group.
fn draft(h: &H) -> Vec<AssemblyLink> {
    h.state().state.tool_library.as_ref().and_then(|v| v.stack.as_ref()).map(|d| d.links.clone()).unwrap_or_default()
}

/// Open the "Add component" combo box and pick the item `text`.
fn add_by_clicks(h: &mut H, text: &str) {
    library_window(h).get_by_role_and_label(Role::ComboBox, stack::ADD).scroll_to_me();
    h.run_steps(4);
    library_window(h).get_by_role_and_label(Role::ComboBox, stack::ADD).click();
    h.run_steps(2);
    h.get_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some(text)).click();
    h.run_steps(3);
}

/// The text the group shows for the resolver's values.
fn value_texts(gauge: f64, diameter: f64, corner: f64) -> [String; 3] {
    [
        format!("{}: {gauge:.3} mm", stack::GAUGE),
        format!("{}: {diameter:.3} mm", stack::DIAMETER),
        format!("{}: {corner:.3} mm", stack::CORNER),
    ]
}

#[test]
fn the_add_component_combo_box_builds_the_stack_and_apply_lands_it() {
    let dir = lib_dir("stack-combo");
    let mut h = shell(&dir);
    shop(&mut h, false);
    open_in_window(&mut h, A);
    assert!(shows(&h, "No component stack: the tool is standalone."));
    for text in ["BT40 CYL 20", "fly-25 in BT40 CYL 20 CSW", "CCMT09T304 in fly-25 CSW1"] {
        add_by_clicks(&mut h, text);
    }
    assert_eq!(ids(&draft(&h)), vec!["bt40-cyl20", "fly-25", INSERT], "each pick adds its part to the draft");
    assert!(shows(&h, "(from the stack edits; not applied)"), "the values of a draft say so");
    let before = done(&h);
    click_window_button(&mut h, "Apply stack");
    let stored = assembly(&h, A).unwrap_or_else(|| panic!("the stack is stored"));
    assert_eq!(ids(&stored), vec!["bt40-cyl20", "fly-25", INSERT]);
    assert_eq!(done(&h), before + 1, "Apply stack is one undo step");
    assert!((tool(&h, A).corner_r - 0.4).abs() < 1e-9, "the insert's corner lands on the tool");
    // The insert holds nothing: the combo offers no part after it but a twin insert.
    undo(&mut h);
    assert_eq!(assembly(&h, A), None, "undo takes the stack away");
    redo(&mut h);
    assert_eq!(assembly(&h, A).as_deref().map(ids), Some(vec!["bt40-cyl20", "fly-25", INSERT]));
}

#[test]
fn the_stack_shows_the_resolved_gauge_diameter_and_corner_or_the_refusal() {
    let dir = lib_dir("stack-values");
    let mut h = shell(&dir);
    shop(&mut h, true);
    open_in_window(&mut h, A);
    let (links, table, current) = {
        let st = &h.state().state;
        (assembly(&h, A).unwrap_or_default(), ta::components(&st.world), tool(&h, A))
    };
    let d = ta::derive(A, &current, &links, &table).unwrap_or_else(|e| panic!("the shop's stack resolves: {e}"));
    for text in value_texts(d.gauge_len, d.tool.diameter, d.tool.corner_r) {
        assert!(shows(&h, &text), "the group shows '{text}'");
    }
    assert!(!shows(&h, "(from the stack edits; not applied)"), "the applied stack needs no note");
    // Without its insert the stack has no cutter: the group says why.
    click_window_button(&mut h, stack::REMOVE);
    let e = ta::derive(A, &current, &links[..2], &table).err().unwrap_or_else(|| panic!("a stack without a cutter is refused"));
    assert!(shows(&h, stack::DOES_NOT_RESOLVE) && !shows(&h, &format!("The stack does not resolve: {e}")), "the page shows the state word only");
    assert!(super::tool_library_assembly::reasons::posted_has(&h, &format!("The stack does not resolve: {e}")), "the refusal is the hover text: {e}");
}

#[test]
fn a_swap_offers_only_parts_that_resolve_and_is_one_undo_step() {
    let dir = lib_dir("stack-swap");
    let mut h = shell(&dir);
    shop(&mut h, true);
    open_in_window(&mut h, A);
    let (links, current) = (assembly(&h, A).unwrap_or_default(), tool(&h, A));
    let view = h.state_mut().state.component_stack_view(A, Some(&current), &links);
    let offered: Vec<Vec<&str>> = view.swaps.iter().map(|s| s.iter().map(|(t, _)| t.as_str()).collect()).collect();
    assert_eq!(offered[0], Vec::<&str>::new(), "no other part takes the spindle side with this stack");
    assert_eq!(offered[1], vec!["fly-32 in BT40 CYL 20 CSW"], "only the other cutter body fits in its place");
    assert_eq!(offered[2], Vec::<&str>::new(), "the document holds one insert");
    let root = stack::swap_label("BT40 CYL 20");
    assert!(library_window(&h).get_by_role_and_label(Role::Button, &root).accesskit_node().is_disabled(), "nothing to offer: the swap is off");

    let before = done(&h);
    let old_d = tool(&h, A).diameter;
    library_window(&h).get_by_role_and_label(Role::Button, &stack::swap_label("fly-25")).scroll_to_me();
    h.run_steps(12);
    library_window(&h).get_by_role_and_label(Role::Button, &stack::swap_label("fly-25")).click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "fly-32 in BT40 CYL 20 CSW").click();
    h.run_steps(3);
    assert_eq!(assembly(&h, A).as_deref().map(ids), Some(vec!["bt40-cyl20", "fly-32", INSERT]), "the body is swapped in place");
    assert_eq!(done(&h), before + 1, "a swap is one undo step");
    assert!(tool(&h, A).diameter > old_d, "the tool follows the wider body");
    undo(&mut h);
    assert_eq!(assembly(&h, A), Some(links.clone()), "undo restores the stack");
    assert!((tool(&h, A).diameter - old_d).abs() < 1e-9, "and the tool");

    // Stack edits that are not applied hold the swap back.
    click_window_button(&mut h, stack::REMOVE);
    assert!(library_window(&h).get_by_role_and_label(Role::Button, &stack::swap_label("fly-25")).accesskit_node().is_disabled());
}

#[test]
fn a_still_frame_builds_no_stack_view() {
    let dir = lib_dir("stack-still");
    let mut h = shell(&dir);
    shop(&mut h, true);
    open_in_window(&mut h, A);
    let builds = |h: &H| h.state().state.component_views.builds().stack;
    let b0 = builds(&h);
    h.run_steps(3);
    assert_eq!(builds(&h), b0, "a still frame builds no stack view");
    click_window_button(&mut h, stack::REMOVE);
    assert!(builds(&h) > b0, "a changed stack builds the view again");
}

#[test]
fn show_compatible_parts_on_a_built_in_tool_lists_its_collets() {
    let dir = lib_dir("stack-collets");
    let mut h = shell(&dir);
    open_library(&mut h);
    pick(&mut h, "builtin:tool:EM-1200-2FL");
    click_window_button(&mut h, components::SHOW_COMPATIBLE);
    for series in ["ER20", "ER25", "ER32", "ER40"] {
        assert!(shows(&h, &format!("{series} collet 12 mm")), "{series}: the 12 mm collet takes the 12 mm shank");
    }
    assert!(!shows(&h, "ER32 collet 10 mm"), "a collet of another bore is hidden");
    assert!(!shows(&h, "BT40 ER32"), "the chuck takes the collet, not the tool");
}

/// #6302 (slice G4): at the normal screen size the kit table's row buttons
/// end inside the tool tab: none is cut by the preview beside it. The
/// buttons draw short words and keep their whole AccessKit names.
#[test]
fn each_row_button_ends_inside_the_tool_tab() {
    let dir = lib_dir("stack-g4-width");
    let mut h = shell(&dir);
    shop(&mut h, true);
    open_in_window(&mut h, A);
    // The kit table publishes the visible rect of its rows (the tab's width).
    let edge = solidcraft_ui_registry::rect_of("dialog:table:tool_library_stack:viewport").map(|r| r.max.x).unwrap_or_else(|| panic!("the stack table is drawn"));
    let w = library_window(&h);
    let buttons: Vec<_> =
        w.query_all_by_role(Role::Button).filter(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with("Edit ") || l.starts_with("Swap "))).collect();
    assert!(buttons.len() >= 4, "the rows show Edit and Swap: {}", buttons.len());
    for b in buttons {
        let right = b.rect().max.x;
        assert!(right <= edge, "{:?} ends at {right}, the table shows up to {edge}", b.accesskit_node().label());
    }
}

/// #6302 (slice G4): at the normal screen size the actions under the table
/// are reached by scrolling; a real pointer click on Apply stack lands the
/// stack in one undo step.
#[test]
fn apply_stack_is_reached_by_scrolling_and_clicked_at_the_normal_screen_size() {
    let dir = lib_dir("stack-g4-apply");
    let mut h = shell(&dir);
    shop(&mut h, false);
    open_in_window(&mut h, A);
    let table = ta::components(&h.state().state.world);
    let mut links: Vec<AssemblyLink> = Vec::new();
    for want in ["bt40-cyl20", "fly-25", INSERT] {
        let offer = stack::candidates(&links, &table);
        let Some((_, link)) = offer.iter().find(|(_, l)| l.component == want) else {
            panic!("{want} is offered");
        };
        links.push(link.clone());
    }
    let doc = h.state().state.doc_version;
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.stack = Some(crate::state::StackDraft { tool: A.to_owned(), synced: doc, links });
    }
    h.run_steps(3);
    let before = done(&h);
    click_window_button(&mut h, "Apply");
    assert_eq!(done(&h), before + 1, "the click on Apply is one undo step");
    assert_eq!(assembly(&h, A).as_deref().map(ids), Some(vec!["bt40-cyl20", "fly-25", INSERT]));
}

/// Field `k` of the stack table's number fields (named by their head and
/// their component): top to bottom and left to right.
fn stack_field(h: &H, k: usize) -> egui_kittest::Node<'_> {
    let named = |n: &egui_kittest::Node<'_>| n.accesskit_node().label().is_some_and(|l| l.starts_with("Turn (") || l.starts_with("Stick-out ("));
    let mut v: Vec<_> = h.query_all_by_role(Role::SpinButton).filter(named).collect();
    v.sort_by(|a, b| (a.rect().min.y.round(), a.rect().min.x).partial_cmp(&(b.rect().min.y.round(), b.rect().min.x)).unwrap_or(std::cmp::Ordering::Equal));
    if k >= v.len() {
        panic!("the stack shows {} number fields, not {}", v.len(), k + 1);
    }
    v.swap_remove(k)
}

/// Type `text` into field `k` by a real click and Enter.
fn type_stack_field(h: &mut H, k: usize, text: &str) {
    stack_field(h, k).click();
    h.run_steps(2);
    stack_field(h, k).type_text(text);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
}

/// #6302 (slice G4), through the real page: a typed Stick-out lands on its
/// own link and a typed Turn on its own; no other link changes; 0 clears
/// the stick-out; Apply stack is one undo step and undo restores both.
#[test]
fn a_typed_turn_and_stick_out_land_on_their_own_link_only() {
    let dir = lib_dir("stack-g4-typed");
    let mut h = shell(&dir);
    shop(&mut h, true);
    open_in_window(&mut h, A);
    library_window(&h).get_by_role_and_label(Role::Button, stack::DETACH).scroll_to_me();
    h.run_steps(8);
    let start = draft(&h);
    let _ = stack_field(&h, 3); // rows 2 and 3: a Turn and a Stick-out field each
    let mount = |l: &[AssemblyLink], i: usize| l[i].mount.clone().unwrap_or_else(|| panic!("link {i} has a mount"));
    // Fields are, in order: row 2 Turn, row 2 Stick-out, row 3 Turn, row 3 Stick-out.
    type_stack_field(&mut h, 1, "12.5");
    let d = draft(&h);
    assert_eq!(mount(&d, 1).projection_mm, Some(12.5), "the stick-out of row 2");
    assert_eq!(mount(&d, 1).z_rot_deg, mount(&start, 1).z_rot_deg, "row 2 keeps its turn");
    assert_eq!(d[0], start[0], "row 1 is unchanged");
    assert_eq!(d[2], start[2], "row 3 is unchanged");
    type_stack_field(&mut h, 2, "30");
    let d = draft(&h);
    assert!((mount(&d, 2).z_rot_deg - 30.0).abs() < 1e-9, "the turn of row 3");
    assert_eq!(mount(&d, 2).projection_mm, mount(&start, 2).projection_mm, "row 3 keeps its stick-out");
    assert_eq!(mount(&d, 1).projection_mm, Some(12.5), "row 2 keeps its stick-out");
    assert_eq!(d[0], start[0]);
    // 0 clears the stick-out of that link.
    type_stack_field(&mut h, 1, "0");
    let d = draft(&h);
    assert_eq!(mount(&d, 1).projection_mm, None, "0 clears the stick-out");
    assert!((mount(&d, 2).z_rot_deg - 30.0).abs() < 1e-9, "row 3 keeps its turn");
    // The stick-out is cleared and the turn of row 3 stays: the stack that Apply lands.
    let want = draft(&h);
    assert_eq!(mount(&want, 1).projection_mm, None);
    assert!((mount(&want, 2).z_rot_deg - 30.0).abs() < 1e-9);
    let current = tool(&h, A);
    let view = h.state_mut().state.component_stack_view(A, Some(&current), &want);
    assert!(matches!(&view.values, Some(Ok(_))), "the typed stack resolves: {:?}", view.values);
    let before = done(&h);
    click_window_button(&mut h, "Apply stack");
    assert_eq!(done(&h), before + 1, "Apply stack is one undo step");
    assert_eq!(assembly(&h, A), Some(want), "the stack holds both typed values");
    undo(&mut h);
    assert_eq!(assembly(&h, A), Some(start), "one undo restores both");
}

/// #6302 (slice G4): a disabled Swap tells why on hover, for each reason.
#[test]
fn a_disabled_swap_shows_its_reason_on_hover() {
    let dir = lib_dir("stack-g4-swap-hover");
    let mut h = shell(&dir);
    shop(&mut h, true);
    open_in_window(&mut h, A);
    super::tool_library_editor::show_section(&mut h, crate::state::ToolSection::Holder);
    let swap = |h: &H, row: &str| library_window(h).get_by_role_and_label(Role::Button, &stack::swap_label(row)).rect().center();
    let shown = |h: &H, text: &str| super::structural::painted(h).into_iter().any(|(t, _)| t.contains(text));
    let at = swap(&h, "BT40 CYL 20");
    h.event(egui::Event::PointerMoved(at));
    h.run_steps(8);
    assert!(shown(&h, "no other part in the document fits here"), "the reason of a swap with nothing to offer");
    // An unapplied stack holds the swap back.
    click_window_button(&mut h, stack::REMOVE);
    let at = swap(&h, "fly-25");
    h.event(egui::Event::PointerMoved(at + egui::vec2(40.0, 40.0)));
    h.run_steps(2);
    h.event(egui::Event::PointerMoved(at));
    h.run_steps(8);
    assert!(shown(&h, "apply or undo the stack edits first"), "the reason of a swap on a stack that is not applied");
}

/// #8277: the stick-out row of a tool built from components is where its
/// holder stands, as the drawing has it, not flutes and shank together.
#[test]
fn the_stick_out_row_and_the_drawing_say_the_same() {
    let dir = lib_dir("stack-stickout");
    let mut h = shell(&dir);
    shop(&mut h, true);
    open_in_window(&mut h, A);
    let at = crate::egui_app::tool_library_dialog::model::last().expect("the drawing").dims.stick_out;
    let t = tool(&h, A);
    assert!((at - (t.flute_len + t.shank_len)).abs() > 1.0, "the holder stands clear of the shank: {at}");
    assert!(shows(&h, &format!("{at:.3} mm")), "the row shows {at}");
    assert!(!shows(&h, &format!("{:.3} mm", t.flute_len + t.shank_len)), "and not the sum");
}
