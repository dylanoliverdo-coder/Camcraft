//! The section tab strip draws as kit segmented controls (#5962 slice 5):
//! one named control for each shown section, one open tab, rows that wrap
//! to the pane width, and a click that only moves the open tab.
//! Provenance: our own tests; no HSMWorks material.

use egui::Vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use super::{SECTIONS, has_section, resolve_tab, tab_bar, tab_rows};
use camcraft_app::operation::OpType;

/// The kit paints in its own faces: install them once, as the app's theme does.
fn fonts_once(ui: &egui::Ui, done: &mut bool) {
    if !*done {
        solidcraft_look::fonts::install(ui.ctx());
        *done = true;
    }
}

fn harness(width: f32) -> Harness<'static, usize> {
    let mut fonts = false;
    let mut h = Harness::builder().with_size(Vec2::new(width, 240.0)).build_ui_state(
        move |ui, open: &mut usize| {
            fonts_once(ui, &mut fonts);
            tab_bar(ui, OpType::Contour, open);
        },
        0_usize,
    );
    h.run_steps(2);
    h
}

fn shown(kind: OpType) -> Vec<usize> {
    (0..SECTIONS.len()).filter(|&i| has_section(kind, i)).collect()
}

#[test]
fn each_shown_section_is_one_named_kit_control() {
    let h = harness(900.0);
    for i in shown(OpType::Contour) {
        assert_eq!(h.query_all_by_label(SECTIONS[i]).count(), 1, "{} is drawn once", SECTIONS[i]);
    }
    assert!(h.query_by_label("Machine").is_none(), "a section the kind lacks has no tab");
}

#[test]
fn exactly_the_open_tab_is_selected() {
    let mut h = harness(900.0);
    *h.state_mut() = 2;
    h.run_steps(2);
    for i in shown(OpType::Contour) {
        let on = h.get_by_label(SECTIONS[i]).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True);
        assert_eq!(on, i == 2, "{}: selected only when open", SECTIONS[i]);
    }
}

#[test]
fn a_click_opens_that_tab_and_nothing_else() {
    let mut h = harness(900.0);
    h.get_by_label("Heights").click();
    h.run_steps(2);
    assert_eq!(*h.state(), 1, "Heights is the open tab");
    h.get_by_label("Feeds").click();
    h.run_steps(2);
    assert_eq!(*h.state(), 4, "Feeds is the open tab");
}

#[test]
fn a_tab_the_kind_lacks_falls_back_to_geometry() {
    let mut open = 5; // Machine: only Part and Probe have it
    let mut fonts = false;
    let mut h = Harness::builder().with_size(Vec2::new(900.0, 120.0)).build_ui(|ui| {
        fonts_once(ui, &mut fonts);
        open = tab_bar(ui, OpType::Contour, &mut open);
    });
    h.run_steps(2);
    drop(h);
    assert_eq!(open, resolve_tab(OpType::Contour, 5));
    assert_eq!(open, 0);
}

#[test]
fn rows_hold_every_section_once_in_order_and_follow_the_room() {
    let mut out = Vec::new();
    let mut fonts = false;
    let mut h = Harness::builder().with_size(Vec2::new(900.0, 120.0)).build_ui(|ui| {
        fonts_once(ui, &mut fonts);
        let all = shown(OpType::Contour);
        out = [1000.0_f32, 200.0, 1.0].map(|room| tab_rows(ui, &all, room)).to_vec();
    });
    h.run_steps(2);
    drop(h);
    let all = shown(OpType::Contour);
    for rows in &out {
        assert_eq!(rows.concat(), all, "no section lost, none reordered");
    }
    assert_eq!(out[0].len(), 1, "a wide pane keeps one row");
    assert!(out[1].len() > 1, "a narrow pane wraps");
    assert_eq!(out[2].len(), all.len(), "a section wider than the room still gets a row of its own");
}

#[test]
fn a_narrow_pane_wraps_yet_keeps_every_section_one_click_away() {
    let mut h = harness(190.0);
    for i in shown(OpType::Contour) {
        assert_eq!(h.query_all_by_label(SECTIONS[i]).count(), 1, "{} is still drawn once", SECTIONS[i]);
    }
    h.get_by_label("Feeds").click();
    h.run_steps(2);
    assert_eq!(*h.state(), 4, "a tab on a later row still opens");
}

#[test]
fn a_still_frame_builds_no_rows_and_a_changed_pane_builds_them_again() {
    super::BUILDS.with(|b| b.set(0));
    let mut fonts = false;
    let mut h = Harness::builder().with_size(Vec2::new(900.0, 240.0)).build_ui_state(
        move |ui, (open, width): &mut (usize, f32)| {
            fonts_once(ui, &mut fonts);
            ui.set_max_width(*width);
            tab_bar(ui, OpType::Contour, open);
        },
        (0_usize, 300.0_f32),
    );
    h.run_steps(3);
    let warm = super::BUILDS.with(std::cell::Cell::get);
    assert!(warm >= 1, "the first frame builds the rows");
    h.run_steps(6);
    assert_eq!(super::BUILDS.with(std::cell::Cell::get), warm, "a still frame computes no rows");
    h.state_mut().1 = 180.0;
    h.run_steps(2);
    assert!(super::BUILDS.with(std::cell::Cell::get) > warm, "a new pane width builds them again");
}

/// Tab walks the segments in section order, across the wrapped rows.
#[test]
fn the_keyboard_walks_the_tabs_in_section_order_across_rows() {
    let mut h = harness(190.0);
    let focused = |h: &Harness<'static, usize>| {
        let hit = std::cell::RefCell::new(None);
        let _ = h
            .query_all_by(|n| {
                if n.is_focused() {
                    *hit.borrow_mut() = n.label().map(|l| l.to_string());
                }
                false
            })
            .count();
        hit.into_inner()
    };
    let mut seen: Vec<String> = Vec::new();
    for _ in 0..12 {
        h.key_press(egui::Key::Tab);
        h.run_steps(2);
        if let Some(l) = focused(&h)
            && SECTIONS.contains(&l.as_str())
            && !seen.contains(&l)
        {
            seen.push(l);
        }
    }
    let want: Vec<String> = shown(OpType::Contour).iter().map(|&i| SECTIONS[i].to_owned()).collect();
    assert_eq!(seen, want, "Tab reaches every tab, row by row, in section order");
}
