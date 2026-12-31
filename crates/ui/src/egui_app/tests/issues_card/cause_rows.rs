//! Flow design 2.7: an Issues row leads with its cause in shop words, its
//! second line has the state word, the count and the remedy, the opened row
//! lists the findings by cause, and each kind of cause has one fix button.
//! Gate map: covers ui::egui_app::issues_card (rows, causes, refusal_field).
//! Provenance: our own tests over our own UI; no HSMWorks material.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::super::operation_state::generate_shallow;
use super::super::pane_fold::{H, make_stale, seeded};
use super::super::structural::painted;
use super::*;
use crate::egui_app::op_tabs::SEC_GEO;
use camcraft_app::cl::MoveKind;
use camcraft_app::schema::Toolpath;
use camcraft_app::verify::Warning;

#[path = "post_agrees.rs"]
mod post_agrees;

fn contour_row(h: &H) -> IssueRow {
    rows_of(h).into_iter().find(|r| r.operation() == Some("Contour1")).expect("the operation's row")
}

/// Put `warnings` on the clean path of Contour1.
fn with_findings(warnings: Vec<Warning>) -> H {
    let mut h = seeded();
    generate_shallow(&mut h);
    let st = &mut h.state_mut().state;
    let e = model::find_by_name(&st.world, "Contour1").expect("op");
    let path = model::toolpath_of(&st.world, &e).expect("generated").path;
    e.entity_view(&st.world).set(Toolpath::new(path, warnings));
    st.doc_version += 1;
    h.run_steps(2);
    h
}

/// The seed: 15 mm flutes in a 32 mm deep cut. The row names that cause, not
/// the count of warnings, and offers the tool.
#[test]
fn a_refused_path_leads_with_its_cause_and_offers_the_tool() {
    let mut h = seeded();
    let row = contour_row(&h);
    // The path also has the shank in the uncut stock: the part is worse, so it leads.
    assert_eq!(row.title(), "Contour1: the shank of EM-0600-4FL goes into the part (flutes 15 mm, the cut is 32 mm deep).");
    let sub = row.subtitle();
    assert!(sub.starts_with("Refused \u{b7} on ") && sub.ends_with(" moves \u{b7} give the tool a neck, or use longer flutes \u{b7} 1 more cause"), "{sub}");
    assert_eq!((row.fix.clone(), row.fix.label()), (Fix::Field("Contour1".into(), "Tool"), "Choose tool"));
    assert!(row.say.stops && row.cause.contains("warnings stop the post"), "the whole reason stays: {}", row.cause);
    // The button opens the operation at the group that has the Tool row.
    open_card(&mut h);
    h.state_mut().state.op_tab = 3;
    h.get_by_label("Choose tool").click();
    h.run_steps(5);
    let st = &h.state().state;
    assert!(matches!(st.pane_target(), crate::state::UiTarget::Operation(n) if n == "Contour1"));
    assert_eq!(st.op_tab, SEC_GEO, "the Tool row stands in the header, over the first group");
}

/// Review notes hold the post as well as the findings do. The row says so
/// while a finding leads it, so the fix of the one does not reveal the other.
#[test]
fn a_refused_path_says_that_review_notes_hold_the_post_too() {
    let mut h = seeded();
    let e = model::find_by_name(&h.state().state.world, "Contour1").expect("op");
    let st = &mut h.state_mut().state;
    let mut meta = model::operation_meta_of(&st.world, &e);
    meta.needs_review = vec!["Legacy rest settings were dropped".into()];
    e.entity_view(&st.world).set(meta);
    st.doc_version += 1;
    h.run_steps(2);
    let row = contour_row(&h);
    assert!(row.title().contains("the shank of EM-0600-4FL goes into"), "the finding leads: {}", row.title());
    assert!(row.subtitle().ends_with("review notes hold the post too"), "{}", row.subtitle());
    assert!(row.cause.contains("\nReview note: Legacy rest settings were dropped"), "{}", row.cause);
}

/// The opened row has one line for each cause, with its count and a
/// "Show move" that moves the camera and writes nothing.
#[test]
fn the_opened_row_groups_the_findings_and_shows_a_move() {
    let shank = |at| Warning::ShankHit { at, part: true, point: None, short_mm: 1.0 };
    let mut h = with_findings(vec![shank(2), shank(3), Warning::RapidInStock { at: 1 }]);
    open_card(&mut h);
    let row = contour_row(&h);
    assert_eq!(row.title(), "Contour1: the shank or the holder of EM-0600-4FL goes into the part.");
    let title = row.title().to_owned();
    assert_eq!(h.query_all_by_label("Show move").count(), 0, "folded: one button for the row");
    h.get_by_role_and_label(Role::DisclosureTriangle, &title).click();
    h.run_steps(4);
    let texts: Vec<String> = painted(&h).into_iter().map(|(t, _)| t).collect();
    for line in ["the shank or the holder of EM-0600-4FL goes into the part, on 2 moves", "a rapid move goes through the stock, on 1 move"] {
        assert!(texts.iter().any(|t| t == line), "{line}: {texts:?}");
    }
    let done = h.state().state.history.done_len();
    h.state_mut().state.cam.target = [-999.0; 3];
    h.query_all_by_label("Show move").next().expect("a Show move for the first cause").click();
    h.run_steps(3);
    let st = &h.state().state;
    assert_ne!(st.cam.target, [-999.0; 3], "the camera looks at the move");
    assert_eq!(st.history.done_len(), done, "view state: no undo step");
}

/// A cause that is a height opens Heights; a cause with no field shows its
/// move; a stale path regenerates.
#[test]
fn the_button_follows_the_kind_of_cause() {
    let rapid = with_findings(vec![Warning::RapidInStock { at: 1 }]);
    let row = contour_row(&rapid);
    assert_eq!((row.fix.clone(), row.fix.label()), (Fix::Field("Contour1".into(), "Clearance Z"), "Open Heights"));
    let gouge = with_findings(vec![Warning::Gouge { at: 2 }]);
    let row = contour_row(&gouge);
    assert_eq!((row.fix.clone(), row.fix.label()), (Fix::ShowMove("Contour1".into(), 2), "Show move"));
    assert_eq!(row.title(), "Contour1: the tool cuts into the finished part.");
    let review = with_findings(vec![Warning::Scallop { at: 2, mm: 0.03, gate_mm: 0.01 }]);
    let row = contour_row(&review);
    assert_eq!((row.level, row.say.stops), (Level::Review, false));
    assert_eq!(row.subtitle(), "Review \u{b7} on 1 move \u{b7} use a smaller stepover");
    let mut stale = seeded();
    make_stale(&mut stale);
    let row = contour_row(&stale);
    assert_eq!(row.fix, Fix::Regenerate("Contour1".into()));
    assert!(row.title().starts_with("Contour1: ") && !row.title().contains("Generate it again"), "{}", row.title());
    assert!(row.subtitle().starts_with("Needs regenerate \u{b7} "), "{}", row.subtitle());
}

/// "stop the post" counts only rows that hold the post: a failed action
/// says "failed".
#[test]
fn the_counts_say_what_stops_the_post() {
    let c = |stops, failed, review, notes| Counts { stops, failed, review, notes, ..Counts::default() };
    assert_eq!(c(2, 2, 2, 0).text(), "2 stop the post \u{b7} 2 to review");
    assert_eq!(c(1, 2, 0, 1).text(), "1 stops the post \u{b7} 1 failed \u{b7} 1 note");
    assert_eq!(c(0, 1, 0, 0).text(), "1 failed");
    assert_eq!(Counts::default().text(), "");
    let mut h = seeded();
    h.state_mut().state.prefs_save_failure = Some("the disk is full".into());
    let rows = rows_of(&h);
    let prefs = rows.iter().find(|r| r.cause.starts_with("Preferences not saved")).expect("the row");
    assert!(!prefs.say.stops, "the post does not wait for it");
    assert!(rows.iter().position(|r| r.say.stops) < rows.iter().position(|r| r == prefs), "what stops the post is first");
}

/// The causes are worded once for each change, and an operation that needs
/// nothing any more leaves no entry.
#[test]
fn a_still_frame_words_no_cause_again() {
    let mut h = seeded();
    open_card(&mut h);
    h.run_steps(2);
    let built = h.state().state.checks_cache.causes.built();
    assert!(built > 0, "the seed's row was worded");
    h.run_steps(10);
    assert_eq!(h.state().state.checks_cache.causes.built(), built, "ten still frames");
    assert_eq!(h.state().state.checks_cache.causes.len(), 1);
    generate_shallow(&mut h);
    h.run_steps(2);
    assert_eq!(h.state().state.checks_cache.causes.len(), 0, "a clean path has no causes");
    let st = &h.state().state;
    let e = model::find_by_name(&st.world, "Contour1").expect("op");
    assert!(model::toolpath_of(&st.world, &e).is_some_and(|tp| tp.path.moves.iter().any(|m| m.kind == MoveKind::Feed)));
}

/// The folded pill is red while a row stops the post, so nobody reads it as a
/// remark (flow design 2.7). The counts in words stay.
#[test]
fn the_pill_is_red_while_a_row_stops_the_post() {
    fn red(shape: &egui::Shape, pill: egui::Rect, ink: egui::Color32) -> bool {
        match shape {
            egui::Shape::Vec(v) => v.iter().any(|s| red(s, pill, ink)),
            egui::Shape::Rect(r) => r.stroke.color == ink && r.stroke.width > 0.0 && (r.rect.center() - pill.center()).length() < 1.0,
            _ => false,
        }
    }
    let is_red = |h: &H| {
        let pill = solidcraft_ui_registry::rect_of("viewport_status:issues:item").expect("the pill is drawn");
        let ink = solidcraft_theme::Tokens::get().error;
        h.output().shapes.iter().any(|c| red(&c.shape, pill, ink))
    };
    let mut h = seeded();
    h.run_steps(3);
    assert!(crate::egui_app::issues_card::rows::Counts::of(&h.state().state).stops > 0);
    assert!(is_red(&h), "a refused operation stops the post");
    super::super::post_refusal::make_the_seed_postable(&mut h);
    h.run_steps(3);
    assert_eq!(crate::egui_app::issues_card::rows::Counts::of(&h.state().state).stops, 0);
    assert!(!is_red(&h), "nothing stops it now");
}

/// The walk of 22 Dec: a long cause wraps whole inside its row (it is not
/// cut), the fix button comes first and Report after it, both inside the
/// row's box, and the row has no delete button with no words.
#[test]
fn a_long_cause_wraps_whole_and_the_fix_comes_first_inside_the_row() {
    let mut h = seeded();
    let long = "the stock band around the part is narrower than the tool, so no cutter position fits; use a smaller tool or a wider stock, then generate again";
    refuse(&mut h, long);
    open_card(&mut h);
    let row = rows_of(&h).into_iter().find(|r| r.fix == Fix::ShowRefusal).expect("row");
    let texts: Vec<String> = painted(&h).into_iter().map(|(t, _)| t).collect();
    assert!(texts.iter().any(|t| t == row.title()), "the whole cause is painted, wrapped, not cut: {texts:?}");
    let summary = h.get_by_role_and_label(Role::DisclosureTriangle, row.title()).rect();
    let fix = h.get_by_label("Show refusal").rect();
    let reports: Vec<egui::Rect> = h.query_all_by_label("Report").map(|n| n.rect()).collect();
    let report = reports.iter().find(|r| r.center().y >= summary.top() && r.center().y <= summary.bottom()).expect("the row's Report");
    assert!(summary.right() <= fix.left() + 1.0 && fix.right() <= report.left() + 1.0, "cause, fix, then Report: {summary:?} {fix:?} {report:?}");
    assert!(fix.center().y >= summary.top() && fix.center().y <= summary.bottom(), "the fix sits in the row: {fix:?} {summary:?}");
    assert!(h.query_by_label("Delete - not available for issues").is_none(), "no word-less delete in an Issues row");
}
