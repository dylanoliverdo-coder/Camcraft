//! #5962 slice 3: a group without a header switch is the kit's section: one
//! disclosure that folds on a click, opens by its default, and keeps its body.
//! Provenance: our own tests over the seam's group helper.

use egui::accesskit::Role;
use egui::Vec2;
use egui_kittest::kittest::Queryable;

use crate::egui_app::test_harness::Harness;

/// The shared harness binds the kit's weight families (as the app does),
/// so this is the kit path, not the fallback heading. `fold` seeds an old
/// egui fold state under the group's key before the first draw.
fn harness(open: bool, fold: Option<bool>) -> Harness<'static> {
    let mut seeded = false;
    let mut h = Harness::builder().with_size(Vec2::new(480.0, 240.0)).build_ui(move |ui| {
        if let Some(old) = fold.filter(|_| !std::mem::replace(&mut seeded, true)) {
            let id = ui.make_persistent_id(("camcraft.group", "Retract Z"));
            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, old).store(ui.ctx());
        }
        super::group_open(ui, "Retract Z", None, open, |ui| super::list_row(ui, "Offset 10.0 mm"));
    });
    h.run();
    h
}

fn shown(h: &Harness<'_>) -> bool {
    h.query_by_label("Offset 10.0 mm").is_some()
}

/// The header is the kit's disclosure (named by the title, with no
/// separate title label as the old heading had), and a click on it folds
/// the body away and opens it again.
#[test]
fn a_group_without_a_switch_is_a_kit_disclosure_that_folds() {
    let mut h = harness(true, None);
    assert!(shown(&h), "an open-by-default group draws its body");
    assert!(h.query_by_role_and_label(Role::Label, "Retract Z").is_none(), "no old title label: the kit draws the header");
    let header = h.get_by_role_and_label(Role::DisclosureTriangle, "Retract Z");
    header.click();
    h.run();
    h.run();
    assert!(!shown(&h), "a click folds the body");
    h.get_by_role_and_label(Role::DisclosureTriangle, "Retract Z").click();
    h.run();
    h.run();
    assert!(shown(&h), "a second click opens it again");
}

/// A group that starts closed draws no body until it is opened.
#[test]
fn a_group_that_starts_closed_draws_no_body() {
    let mut h = harness(false, None);
    assert!(!shown(&h), "a closed-by-default group draws no body");
    h.get_by_role_and_label(Role::DisclosureTriangle, "Retract Z").click();
    h.run();
    h.run();
    assert!(shown(&h), "a click opens it");
}

/// A group that the user folded with the old heading stays folded under
/// the kit section, and one that the user opened stays open.
#[test]
fn the_old_fold_state_carries_over_to_the_kit_section() {
    let h = harness(true, Some(false));
    assert!(!shown(&h), "an old folded group stays folded");
    let h = harness(false, Some(true));
    assert!(shown(&h), "an old opened group stays open");
}

/// A group with a header switch keeps its own header (the kit has no
/// header switch yet): the switch is there and an off group draws no body.
#[test]
fn a_group_with_a_switch_keeps_its_header_and_hides_an_off_body() {
    let mut h = Harness::builder().with_size(Vec2::new(480.0, 240.0)).build_ui_state(
        |ui, on: &mut bool| {
            super::group(ui, "Retract Z", Some(on), |ui| super::list_row(ui, "Offset 10.0 mm"));
        },
        false,
    );
    h.run();
    assert!(h.query_by_role_and_label(Role::CheckBox, "Use Retract Z").is_some());
    assert!(h.query_by_label("Offset 10.0 mm").is_none(), "an off group draws no body");
}

/// #6369 with #5962: a page's one-line summary under a closed group reads
/// the kit section's fold. An open kit group shows no summary; a folded
/// one shows it.
#[test]
fn a_summary_shows_only_under_a_folded_kit_group() {
    let mut h = Harness::builder().with_size(Vec2::new(480.0, 240.0)).build_ui(|ui| {
        super::group(ui, "Retract Z", None, |ui| super::list_row(ui, "Offset 10.0 mm"));
        if !super::group_body_shown(ui, "Retract Z", true, true) {
            super::list_row(ui, "Summary line");
        }
    });
    h.run();
    assert!(shown(&h), "the group starts open");
    assert!(h.query_by_label("Summary line").is_none(), "no summary under an open kit group");
    h.get_by_role_and_label(Role::DisclosureTriangle, "Retract Z").click();
    h.run();
    h.run();
    assert!(!shown(&h), "the click folds the group");
    assert!(h.query_by_label("Summary line").is_some(), "a folded kit group shows its summary");
}

/// Where the kit's weight families are not bound (a bare context, as in
/// the first frame before the theme binds its fonts), a group draws the
/// old heading: its title is painted as written. The kit's caption would
/// be painted in capitals with no glyphs (egui has no face for the family).
#[test]
fn a_group_draws_the_old_heading_without_the_kit_fonts() {
    fn walk(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_owned()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let ctx = egui::Context::default();
    let mut body = None;
    let mut texts = Vec::new();
    for _ in 0..2 {
        let out = ctx.run_ui(egui::RawInput::default(), |ui| {
            body = super::group(ui, "Retract Z", None, |_| "drawn").inner;
        });
        texts.clear();
        out.shapes.iter().for_each(|s| walk(&s.shape, &mut texts));
        out.drop_without_applying_deltas();
    }
    assert_eq!(body, Some("drawn"), "the group draws its body without the kit fonts");
    assert!(texts.iter().any(|t| t == "Retract Z"), "the old heading paints the title: {texts:?}");
}
