//! The stick-out and the length of a tool land together, on every way out, and
//! the holder is swept from there. The numbers: EM-0600-4FL has 15 mm flutes
//! and 40 mm shank outside the holder, 55 mm together; BT30 ER20 stands 60 mm
//! from its gauge line to its nose.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::egui_app::tool_holder_picker, ui::state.
//! Provenance: our own tests over the document and over the bands that the
//! collision check sweeps; no HSMWorks material involved.

use camcraft_app::holder_library::HolderRef;
use camcraft_app::tool_body;
use camcraft_app::units::Unit;

use egui_kittest::kittest::NodeT;

use super::super::tool_library_assembly::{holder, pick, reference, reasons::posted_has, shows, window};
use super::super::tool_library_editor::{H, click_window_button, draft, library_window, open_in_window, tool};
use super::super::*;
use super::{TOOL, close_window, open_tool};
use crate::egui_app::tool_library_dialog::frame::{APPLY, BACK};
use crate::egui_app::tool_library_dialog::model as preview;
use crate::state::{CommandKind, ComponentAction, ErrorScope};

const BT30: &str = "BT30 ER20";

type Out = (&'static str, fn(&mut H));

/// Apply, and two ways that leave the editor.
const OUT: [Out; 3] = [("Apply", |h| click_window_button(h, APPLY)), ("List", |h| click_window_button(h, BACK)), ("the cross", close_window)];

fn held() -> H {
    let mut h = window();
    pick(&mut h, BT30);
    click_window_button(&mut h, APPLY);
    h.run_steps(2);
    assert_eq!((stick(&h), swept(&h, TOOL)), (Some(55.0), 55.0));
    h
}

fn stick(h: &H) -> Option<f64> {
    reference(h, TOOL).map(|r| r.projection)
}

fn long(h: &H, name: &str) -> f64 {
    let t = tool(h, name);
    t.flute_len + t.shank_len
}

/// The height above the tip from which the collision check sweeps something
/// thicker than the shank: the holder.
fn swept(h: &H, name: &str) -> f64 {
    let st = &h.state().state;
    let e = model::find_by_name(&st.world, name).expect("the tool");
    let t = tool(h, name);
    let bands = match tool_body::body_of(&st.world, &e) {
        Some(b) => tool_body::checked_bands(&t, &b).expect("a spindle body"),
        None => tool_body::stack(&t.geom(), None).bands.iter().map(|b| (b.above, b.len, b.r)).collect(),
    };
    bands.iter().filter(|b| b.2 > t.shank_d * 0.5 + 1.0).map(|b| b.0).fold(f64::INFINITY, f64::min)
}

fn steps(h: &H) -> usize {
    h.state().state.history.done_len()
}

fn status(h: &H) -> String {
    h.state().state.status.to_string()
}

/// 20 mm shorter: 35 mm. 10 mm longer: 65 mm. Seen in the row and in the
/// drawing first; then one step, the same on each way out.
#[test]
fn the_stick_out_follows_the_length_on_every_way_out() {
    for (name, out) in OUT {
        for (by, want) in [(-20.0, 35.0), (10.0, 65.0)] {
            let mut h = held();
            let done = steps(&h);
            draft(&mut h).shank_len += by;
            h.run_steps(2);
            assert_eq!(holder(&mut h).projection, want, "the row");
            assert_eq!(preview::last().expect("the drawing").dims.stick_out, want, "the drawing");
            assert!(shows(&h, &format!("The stick-out follows the length: {want:.3} mm.")), "the word");
            assert_eq!(stick(&h), Some(55.0), "nothing landed yet");
            out(&mut h);
            h.run_steps(3);
            assert_eq!((long(&h, TOOL), stick(&h), swept(&h, TOOL)), (want, Some(want), want), "{name}: {}", status(&h));
            assert_eq!(steps(&h), done + 1, "{name}: one step");
            crate::actions::undo(&mut h.state_mut().state);
            h.run_steps(3);
            assert_eq!((long(&h, TOOL), stick(&h), swept(&h, TOOL)), (55.0, Some(55.0), 55.0), "{name}: one undo");
        }
    }
}

/// The length is typed in its field and the click on "‹ List" ends the field:
/// the stick-out sees it in that frame.
#[test]
fn a_length_that_the_click_out_ends_takes_the_stick_out_with_it() {
    let mut h = held();
    draft(&mut h).shank_len = 20.0;
    // No frame between the number and the way out.
    crate::egui_app::tool_library_dialog::leave::open_tool(&mut h.state_mut().state, "EM-0800-4FL");
    h.run_steps(3);
    assert_eq!((long(&h, TOOL), stick(&h), swept(&h, TOOL)), (35.0, Some(35.0), 35.0), "{}", status(&h));
}

/// A measured stick-out, typed with the longer length or stored before, is
/// never followed away: 50 mm stays under a tool of 80 mm, also when another
/// field is applied after it.
#[test]
fn a_measured_stick_out_stays() {
    for (name, out) in OUT {
        let mut h = held();
        draft(&mut h).shank_len += 25.0;
        holder(&mut h).projection = 50.0;
        h.run_steps(2);
        click_window_button(&mut h, APPLY);
        h.run_steps(3);
        assert_eq!((long(&h, TOOL), stick(&h), swept(&h, TOOL)), (80.0, Some(50.0), 50.0), "{}", status(&h));
        assert_eq!((holder(&mut h).projection, h.state().state.unapplied_drafts()), (50.0, Vec::new()), "nothing comes back over it");
        draft(&mut h).vendor = "Acme".into();
        draft(&mut h).shank_len += 5.0;
        h.run_steps(2);
        out(&mut h);
        h.run_steps(3);
        assert_eq!((long(&h, TOOL), stick(&h), swept(&h, TOOL)), (85.0, Some(50.0), 50.0), "{name}: {}", status(&h));
    }
}

/// Measured 50 mm, and the tool gets 35 mm long: the stick-out goes down to
/// 35, and the page says it first.
#[test]
fn a_measured_stick_out_goes_down_to_a_shorter_tool() {
    let mut h = held();
    holder(&mut h).projection = 50.0;
    h.run_steps(2);
    click_window_button(&mut h, APPLY);
    h.run_steps(2);
    assert_eq!(stick(&h), Some(50.0));
    draft(&mut h).shank_len -= 20.0;
    h.run_steps(2);
    assert!(shows(&h, "The tool is shorter now: the stick-out goes down from 50.000 mm to 35.000 mm."));
    click_window_button(&mut h, BACK);
    h.run_steps(3);
    assert_eq!((long(&h, TOOL), stick(&h), swept(&h, TOOL)), (35.0, Some(35.0), 35.0), "{}", status(&h));
}

/// 60 mm typed for a tool of 55 mm: refused with both numbers, on each way.
#[test]
fn a_stick_out_longer_than_the_tool_is_refused() {
    for (name, out) in OUT {
        let mut h = held();
        holder(&mut h).projection = 60.0;
        h.run_steps(2);
        let why = "The stick-out 60.000 mm is longer than the tool outside the holder, 55.000 mm";
        assert!(shows(&h, why), "the page says it");
        assert!(library_window(&h).get_by_role_and_label(egui::accesskit::Role::Button, APPLY).accesskit_node().is_disabled(), "Apply is shut before the click");
        out(&mut h);
        h.run_steps(3);
        assert_eq!((stick(&h), open_tool(&h).as_deref()), (Some(55.0), Some(TOOL)), "{name}: the editor stays, nothing lands");
        assert_eq!(holder(&mut h).projection, 60.0, "{name}: the number stays for correction");
    }
}

/// An older document: 35 mm tool, stick-out 55 mm. A look changes nothing and
/// the page says it; another field can be edited; the next length sets it right.
#[test]
fn an_old_document_with_a_stick_out_that_is_too_long_is_said_and_not_changed() {
    let mut h = held();
    let short = camcraft_app::tools::Tool { shank_len: 20.0, ..tool(&h, TOOL) };
    h.state_mut().state.pending.push_back(CommandKind::ChangeTool { name: TOOL.into(), tool: short });
    h.run_steps(3);
    let done = steps(&h);
    assert_eq!((long(&h, TOOL), stick(&h)), (35.0, Some(55.0)), "as an old file has it");
    assert!(shows(&h, "The stored stick-out 55.000 mm is longer than the tool outside the holder, 35.000 mm"));
    click_window_button(&mut h, BACK);
    h.run_steps(3);
    assert_eq!((steps(&h), stick(&h), open_tool(&h)), (done, Some(55.0), None), "a look writes nothing");
    open_in_window(&mut h, TOOL);
    draft(&mut h).vendor = "Acme".into();
    click_window_button(&mut h, APPLY);
    h.run_steps(2);
    assert_eq!((tool(&h, TOOL).catalog.vendor.as_deref(), stick(&h)), (Some("Acme"), Some(55.0)), "{}", status(&h));
    draft(&mut h).shank_len = 25.0;
    click_window_button(&mut h, BACK);
    h.run_steps(3);
    assert_eq!((long(&h, TOOL), stick(&h), swept(&h, TOOL)), (40.0, Some(40.0), 40.0), "{}", status(&h));
}

/// A holder that is picked with a shorter length stands at that length; one
/// that is picked over a measured stick-out keeps the measure.
#[test]
fn a_picked_holder_stands_at_the_length_in_the_form() {
    let mut h = window();
    draft(&mut h).shank_len -= 20.0;
    pick(&mut h, BT30);
    click_window_button(&mut h, BACK);
    h.run_steps(3);
    assert_eq!((long(&h, TOOL), stick(&h), swept(&h, TOOL)), (35.0, Some(35.0), 35.0), "{}", status(&h));
    let mut h = held();
    holder(&mut h).projection = 50.0;
    h.run_steps(2);
    pick(&mut h, "BT40 ER32");
    click_window_button(&mut h, BACK);
    h.run_steps(3);
    assert_eq!((stick(&h), swept(&h, TOOL)), (Some(50.0), 50.0), "{}", status(&h));
    assert_eq!(reference(&h, TOOL).map(|r| r.gauge_len), camcraft_app::holder_library::find("BT40 ER32").ok().map(|e| e.gauge_len), "the gauge length is the new holder's own");
}

/// Longer flutes that stand in the old holder and not in the new place are
/// taken: 60 mm flutes, 40 mm shank, holder at 100 mm.
#[test]
fn longer_flutes_are_judged_with_the_holder_that_lands_with_them() {
    let mut h = held();
    draft(&mut h).flute_len = 60.0;
    h.run_steps(2);
    click_window_button(&mut h, APPLY);
    h.run_steps(3);
    assert_eq!((tool(&h, TOOL).flute_len, stick(&h), swept(&h, TOOL)), (60.0, Some(100.0), 100.0), "{}", status(&h));
}

/// The page marks a 20 mm shank in an ER20 chuck as refused: no way out lands
/// it. The number stays in the editor.
#[test]
fn a_shank_that_the_kept_holder_refuses_does_not_land() {
    for (name, out) in OUT {
        let mut h = held();
        draft(&mut h).shank_d = 20.0;
        h.run_steps(2);
        assert!(posted_has(&h, "does not fit"), "the page marks it");
        out(&mut h);
        h.run_steps(3);
        assert_eq!((tool(&h, TOOL).shank_d, open_tool(&h).as_deref()), (8.0, Some(TOOL)), "{name}: {}", status(&h));
        assert!(h.state().state.error_for(ErrorScope::Tool).is_some_and(|m| m.contains("does not fit")), "{name}: {}", status(&h));
        assert_eq!(draft(&mut h).shank_d, 20.0);
    }
}

/// The holder of the machine follows too, and stays an assumed one: the check
/// keeps its minimum envelope.
#[test]
fn the_holder_of_the_machine_follows_and_stays_assumed() {
    let mut h = held();
    let st = &mut h.state_mut().state;
    let set = camcraft_app::commands::SetToolBody::assumed(&st.world, TOOL, BT30).expect("the machine's holder");
    st.history.execute(&st.world, set);
    st.doc_version += 1;
    h.run_steps(2);
    let assumed = |h: &H| {
        let st = &h.state().state;
        model::find_by_name(&st.world, TOOL).and_then(|e| tool_body::body_of(&st.world, &e)).is_some_and(|b| b.machine_default)
    };
    assert!(assumed(&h));
    draft(&mut h).shank_len -= 20.0;
    click_window_button(&mut h, BACK);
    h.run_steps(3);
    assert_eq!((long(&h, TOOL), stick(&h), swept(&h, TOOL)), (35.0, Some(35.0), 35.0), "{}", status(&h));
    assert!(assumed(&h), "still the machine's holder, with its floor");
    // The user's own stick-out makes it his holder.
    open_in_window(&mut h, TOOL);
    holder(&mut h).projection = 30.0;
    click_window_button(&mut h, BACK);
    h.run_steps(3);
    assert_eq!((stick(&h), assumed(&h)), (Some(30.0), false), "{}", status(&h));
}

/// A component stack gives the tool its lengths: the form cannot make them
/// another number under the stack's holder.
#[test]
fn the_lengths_of_a_stack_are_not_changed_under_it() {
    let mut h = held();
    // 10 mm of the shank in the collet: the stack gives the same tool.
    holder(&mut h).projection = 45.0;
    h.run_steps(2);
    click_window_button(&mut h, APPLY);
    h.run_steps(2);
    h.state_mut().state.queue_component(ComponentAction::Convert { tools: vec![TOOL.into()] });
    h.run_steps(4);
    let stacked = |h: &H| {
        let st = &h.state().state;
        model::find_by_name(&st.world, TOOL).and_then(|e| camcraft_app::tool_assembly::assembly_of(&st.world, &e)).is_some()
    };
    assert!(stacked(&h), "{}", status(&h));
    let (was, foot) = (long(&h, TOOL), swept(&h, TOOL));
    draft(&mut h).shank_len -= 20.0;
    h.run_steps(2);
    click_window_button(&mut h, BACK);
    h.run_steps(3);
    assert_eq!((long(&h, TOOL), swept(&h, TOOL), open_tool(&h).as_deref()), (was, foot, Some(TOOL)), "{}", status(&h));
    assert!(status(&h).contains("component stack"), "{}", status(&h));
    click_window_button(&mut h, crate::egui_app::tool_library_dialog::frame::REVERT);
    draft(&mut h).vendor = "Acme".into();
    click_window_button(&mut h, BACK);
    h.run_steps(3);
    assert_eq!((tool(&h, TOOL).catalog.vendor.as_deref(), open_tool(&h)), (Some("Acme"), None), "another field lands: {}", status(&h));
}

/// A drawn holder stands where it is drawn, from 45 mm: a tool of 35 mm does
/// not reach it, one of 50 mm does.
#[test]
fn a_drawn_holder_is_not_left_above_the_end_of_the_tool() {
    let mut h = held();
    let p = camcraft_app::spun::SpunPoint::line;
    let points = Some(vec![p(45.0, 0.0), p(45.0, 20.0), p(80.0, 20.0), p(80.0, 0.0)]);
    h.state_mut().state.pending.push_back(CommandKind::SetToolProfile { name: TOOL.into(), points });
    h.run_steps(3);
    assert_eq!(swept(&h, TOOL), 45.0, "{}", status(&h));
    draft(&mut h).shank_len = 20.0;
    click_window_button(&mut h, BACK);
    h.run_steps(3);
    assert_eq!((long(&h, TOOL), open_tool(&h).as_deref()), (55.0, Some(TOOL)), "{}", status(&h));
    assert!(status(&h).contains("45.000 mm") && status(&h).contains("35.000 mm"), "both numbers: {}", status(&h));
    draft(&mut h).shank_len = 35.0;
    click_window_button(&mut h, BACK);
    h.run_steps(3);
    assert_eq!((long(&h, TOOL), swept(&h, TOOL)), (50.0, 45.0), "{}", status(&h));
}

/// Another type, a copy, a new tool and inches: the holder stands at the
/// length of the tool in each.
#[test]
fn the_rule_holds_for_a_type_a_copy_a_new_tool_and_inches() {
    // A copy has the numbers of its source, and follows its own length.
    let mut h = held();
    h.state_mut().state.pending.push_back(CommandKind::DuplicateTool(TOOL.into()));
    h.run_steps(4);
    let copy = open_tool(&h).expect("the copy");
    assert_ne!(copy, TOOL);
    assert_eq!(swept(&h, &copy), 55.0);
    draft(&mut h).shank_len -= 20.0;
    click_window_button(&mut h, BACK);
    h.run_steps(3);
    assert_eq!((long(&h, &copy), swept(&h, &copy), swept(&h, TOOL)), (35.0, 35.0, 55.0), "{}", status(&h));
    // Another type of milling tool, 10 mm longer (no operation uses the copy).
    open_in_window(&mut h, &copy);
    draft(&mut h).kind = 1;
    draft(&mut h).shank_len += 10.0;
    click_window_button(&mut h, BACK);
    h.run_steps(3);
    assert_eq!((tool(&h, &copy).kind, swept(&h, &copy)), (camcraft_app::tools::ToolKind::BallNose, 45.0), "{}", status(&h));
    // Inches: the shank 1 in shorter is 25.4 mm: 29.6 mm.
    let mut h = held();
    h.state_mut().state.pending.push_back(CommandKind::SetUnits(Unit::Inches));
    h.run_steps(2);
    draft(&mut h).shank_len -= 25.4;
    h.run_steps(2);
    assert!(shows(&h, "The stick-out follows the length: 1.165"), "29.6 / 25.4 = 1.165");
    click_window_button(&mut h, BACK);
    h.run_steps(3);
    assert!((swept(&h, TOOL) - 29.6).abs() < 1e-9 && (long(&h, TOOL) - 29.6).abs() < 1e-9, "{}", status(&h));
    // A new tool, 6 mm flutes and 20 mm shank, with the holder of its form.
    let mut h = shell_harness();
    h.run_steps(2);
    crate::actions::begin_new_tool(&mut h.state_mut().state);
    h.run_steps(3);
    let name = draft(&mut h).name.clone();
    (draft(&mut h).flute_len, draft(&mut h).shank_len) = (6.0, 20.0);
    h.run_steps(2);
    let shown = preview::last().expect("the drawing").dims.stick_out;
    library_window(&h).get_by_label("Add tool").click();
    h.run_steps(4);
    assert_eq!((shown, swept(&h, &name)), (26.0, 26.0), "{}", status(&h));
}

/// One reference, whichever way it lands (the numbers above are its parts).
#[test]
fn apply_and_leaving_give_the_same_holder() {
    let refs: Vec<Option<HolderRef>> = OUT
        .iter()
        .map(|(_, out)| {
            let mut h = held();
            draft(&mut h).shank_len -= 20.0;
            draft(&mut h).vendor = "Acme".into();
            holder(&mut h).gauge = 63.0;
            h.run_steps(2);
            out(&mut h);
            h.run_steps(3);
            reference(&h, TOOL)
        })
        .collect();
    let want = Some(HolderRef { entry: BT30.into(), gauge_len: 63.0, projection: 35.0 });
    assert!(refs.iter().all(|r| *r == want), "{refs:?}");
}
