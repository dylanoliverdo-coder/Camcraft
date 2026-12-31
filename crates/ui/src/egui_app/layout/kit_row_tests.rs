//! #5962 slice 1: the seam's rows on the kit row keep their label column,
//! their names, a hint given after the row, and a tall control.
//! Provenance: our own tests over the seam's kit row adapter.

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::egui_app::test_harness::Harness;

/// The label column comes from the kit's `form_label_width` token: half
/// the row, never under the kit's widest column, and never so wide that
/// the control loses its room.
#[test]
fn label_column_follows_the_kit_token_and_keeps_the_control_room() {
    let floor = solidcraft_theme::Tokens::get().form_label_width * 1.6;
    assert_eq!(super::label_floor(), floor);
    assert_eq!(super::label_width(600.0, 96.0), 300.0, "a wide pane gives half the row");
    assert_eq!(super::label_width(floor * 1.5, 0.0), floor, "a narrow pane keeps the kit's widest column");
    let narrow = super::label_width(200.0, 96.0);
    assert!(narrow + super::label_gap() + 96.0 <= 200.0 + 1e-3, "the control keeps its room: {narrow}");
}

#[derive(Default)]
struct Names {
    on: bool,
    text: String,
}

/// The decision of #5962: a control in a kit row has ONE accessible name,
/// the `labelled_by` relation to the row's label node, as the seam's rows
/// named their controls before. The copy of the row's text that the kit's
/// own check box takes, and the one `name_by_row` gives a native text
/// field, is cleared, so a query by the name finds the control alone.
#[test]
fn a_row_names_its_kit_and_native_controls_once() {
    let mut h = Harness::builder().with_size(egui::Vec2::new(480.0, 160.0)).build_ui_state(
        |ui, n: &mut Names| {
            super::super::check_row(ui, "Flood coolant", &mut n.on);
            super::super::text_row(ui, "Vendor", &mut n.text, "kit_row_vendor", 120.0);
        },
        Names::default(),
    );
    h.run();
    for (role, name) in [(Role::CheckBox, "Flood coolant"), (Role::TextInput, "Vendor")] {
        let named: Vec<_> = h
            .root()
            .children_recursive()
            .filter(|n| n.accesskit_node().role() == role)
            .map(|n| (n.accesskit_node().label(), n.accesskit_node().labelled_by().count()))
            .collect();
        assert_eq!(named, vec![(Some(name.to_owned()), 1)], "{role:?} {name}");
        assert_eq!(h.get_by_label(name).accesskit_node().role(), role, "a query by the name finds the control");
    }
    h.get_by_role_and_label(Role::Label, "Flood coolant").click();
    h.run();
    assert!(h.state().on, "the caption still toggles the box");
}

/// A `hint` given after its row becomes the row label's hover text (and
/// its description), and the rows' memory forgets a row that is gone.
#[test]
fn a_hint_after_a_row_reaches_the_label_and_the_memory_prunes() {
    let mut h = Harness::builder().with_size(egui::Vec2::new(480.0, 120.0)).build_ui_state(
        |ui, shown: &mut bool| {
            super::super::prop_row(ui, "Spindle", |ui| ui.label("S1"));
            if *shown {
                super::super::prop_row(ui, "Feed per tooth", |ui| ui.label("0.05"));
                super::super::hint(ui, "The chip each flute takes.");
            }
        },
        true,
    );
    h.run();
    h.run_steps(2);
    let label = h.get_by_role_and_label(Role::Label, "Feed per tooth");
    assert_eq!(label.accesskit_node().description().as_deref(), Some("The chip each flute takes."));
    assert_eq!(super::book_len(&h.ctx), 1);
    let first = super::book_hints(&h.ctx);
    h.run_steps(3);
    let later = super::book_hints(&h.ctx);
    assert!(first.len() == 1 && later.len() == 1 && std::sync::Arc::ptr_eq(&first[0], &later[0]), "an unchanged hint is not copied each frame");
    *h.state_mut() = false;
    h.run_steps(3);
    assert_eq!(super::book_len(&h.ctx), 0, "a row no longer drawn leaves the memory");
}

/// A control taller than one line (the tool's notes field) gets a row
/// that holds it: the kit row would clip it to one line.
#[test]
fn a_tall_control_gets_a_row_that_holds_it() {
    let mut h = Harness::builder().with_size(egui::Vec2::new(480.0, 240.0)).build_ui_state(
        |ui, text: &mut String| {
            super::super::prop_row(ui, "Notes", |ui| {
                let r = ui.add(egui::TextEdit::multiline(text).id_salt("kit_row_notes").desired_rows(4));
                super::super::name_by_row(ui, r)
            });
            ui.label("After the notes");
        },
        "one\ntwo\nthree\nfour".to_owned(),
    );
    h.run();
    let notes = h.get_by(|n| n.role() != Role::Label && n.label().as_deref() == Some("Notes")).rect();
    let after = h.get_by_role_and_label(Role::Label, "After the notes").rect();
    assert!(notes.height() > solidcraft_ui_kit::row_height(), "the field is taller than one row: {notes:?}");
    assert!(after.top() >= notes.bottom() - 0.5, "the next line starts under the whole field: {notes:?} {after:?}");
}

#[derive(Default)]
struct Hints {
    later: bool,
    second: bool,
}

fn description(h: &Harness<'_, Hints>, label: &str) -> Option<String> {
    h.get_by_role_and_label(Role::Label, label).accesskit_node().description()
}

/// A row with its own help and a hint after it, or with two hints after
/// it, shows every text on its label's hover (the label showed every
/// tooltip before #5962); a hint no longer given leaves the label.
#[test]
fn every_hint_reaches_the_label_and_a_dropped_hint_leaves_it() {
    let mut h = Harness::builder().with_size(egui::Vec2::new(480.0, 160.0)).build_ui_state(
        |ui, s: &mut Hints| {
            super::super::prop_row_hint(ui, "Feed per tooth", "Own help.", |ui| ui.label("0.05"));
            if s.later {
                super::super::hint(ui, "Later hint.");
            }
            super::super::prop_row(ui, "Stepover", |ui| ui.label("40 %"));
            super::super::hint(ui, "First hint.");
            if s.second {
                super::super::hint(ui, "Second hint.");
            }
        },
        Hints { later: true, second: true },
    );
    h.run();
    h.run_steps(2);
    let feed = description(&h, "Feed per tooth").unwrap_or_default();
    assert!(feed.contains("Own help.") && feed.contains("Later hint."), "help and later hint: {feed}");
    let step = description(&h, "Stepover").unwrap_or_default();
    assert!(step.contains("First hint.") && step.contains("Second hint."), "both hints: {step}");
    h.state_mut().later = false;
    h.state_mut().second = false;
    h.run_steps(3);
    assert_eq!(description(&h, "Feed per tooth").as_deref(), Some("Own help."), "the dropped hint leaves the label");
    assert_eq!(description(&h, "Stepover").as_deref(), Some("First hint."), "the dropped second hint leaves the label");
}

/// Two rows with the same label keep their own hints (#6472 pre-review).
#[test]
fn two_rows_with_one_label_keep_their_own_hints() {
    let mut h = Harness::builder().with_size(egui::Vec2::new(480.0, 160.0)).build_ui(|ui| {
        super::super::prop_row(ui, "Offset", |ui| ui.label("1.0"));
        super::super::hint(ui, "The first offset.");
        super::super::prop_row(ui, "Offset", |ui| ui.label("2.0"));
        super::super::hint(ui, "The second offset.");
    });
    h.run();
    h.run_steps(2);
    let mut seen: Vec<String> = h
        .root()
        .children_recursive()
        .filter(|n| n.accesskit_node().role() == Role::Label && n.accesskit_node().value().as_deref() == Some("Offset"))
        .filter_map(|n| n.accesskit_node().description())
        .collect();
    seen.sort();
    assert_eq!(seen, vec!["The first offset.".to_owned(), "The second offset.".to_owned()]);
}

/// An empty hint opens no tooltip and keeps no entry.
#[test]
fn an_empty_hint_keeps_nothing() {
    let mut h = Harness::builder().with_size(egui::Vec2::new(480.0, 120.0)).build_ui(|ui| {
        super::super::prop_row(ui, "Coolant", |ui| ui.label("Flood"));
        super::super::hint(ui, "");
        super::super::prop_row_hint(ui, "Spindle", "", |ui| ui.label("S1"));
    });
    h.run();
    h.run_steps(2);
    assert_eq!(super::book_len(&h.ctx), 0, "no entry for an empty hint");
    for row in ["Coolant", "Spindle"] {
        let d = h.get_by_role_and_label(Role::Label, row).accesskit_node().description();
        assert!(d.as_deref().is_none_or(|d| d == row), "{row} has no empty tooltip: {d:?}");
    }
}

/// A control that fills whatever height it gets grows its row exactly
/// twice, and a tall row goes back to the kit's height when it left the
/// screen and comes back with a one-line control.
#[test]
fn a_filling_control_grows_twice_and_a_tall_row_resets_off_screen() {
    // 0: a filling control (10 more than its row); 1: off screen; 2: a
    // one-line control.
    let harness = |phase: u8| {
        Harness::builder().with_size(egui::Vec2::new(480.0, 600.0)).build_ui_state(
            |ui, phase: &mut u8| {
                if *phase != 1 {
                    let fill = *phase == 0;
                    super::super::prop_row(ui, "Notes", |ui| {
                        let h = if fill { ui.available_height() + 10.0 } else { 12.0 };
                        ui.allocate_space(egui::vec2(20.0, h));
                    });
                }
                ui.label("After the notes");
            },
            phase,
        )
    };
    let top = |h: &Harness<'_, u8>| h.get_by_role_and_label(Role::Label, "After the notes").rect().top();
    let mut one_line = harness(2);
    one_line.run();
    let line_top = top(&one_line);
    let mut h = harness(0);
    h.run();
    h.run_steps(4);
    // The row grew exactly MAX_GROWTH (2) times, by 10 each, then stopped.
    // (The next line moves by more than that: a control that fills more
    // than its row also pushes what follows.)
    let line = solidcraft_ui_kit::row_height();
    let (tall, grown) = super::book_growth(&h.ctx).unwrap_or_default();
    assert_eq!(grown, 2, "two growths");
    assert!((tall - (line + 20.0)).abs() < 0.5, "the row is 20 over the kit's height: {tall}");
    *h.state_mut() = 1;
    h.run_steps(3);
    *h.state_mut() = 2;
    h.run_steps(3);
    assert!((top(&h) - line_top).abs() < 1.0, "the row is back at the kit's height: {} vs {line_top}", top(&h));
}

/// The kit copies a hover text each time it gets one, so with no pointer
/// on a row and no AccessKit reader, no row hands it one.
#[test]
fn no_hover_text_is_handed_over_without_a_pointer_or_a_reader() {
    let ctx = egui::Context::default();
    super::TIPS_HANDED.with(|n| n.set(0));
    for _ in 0..5 {
        let out = ctx.run_ui(egui::RawInput::default(), |ui| {
            super::super::prop_row_hint(ui, "Feed per tooth", "Own help.", |ui| ui.label("0.05"));
            super::super::prop_row(ui, "Stepover", |ui| ui.label("40 %"));
            super::super::hint(ui, "A later hint.");
        });
        out.drop_without_applying_deltas();
    }
    assert_eq!(super::TIPS_HANDED.with(std::cell::Cell::get), 0, "no hover text copied over 5 still frames");
}

/// A widget added above a row keeps the row's hint and height: the key is
/// the ui, the label and its count, not a position (#6472 pre-review).
#[test]
fn a_widget_added_above_keeps_the_rows_hint_and_height() {
    let mut h = Harness::builder().with_size(egui::Vec2::new(480.0, 400.0)).build_ui_state(
        |ui, extra: &mut bool| {
            if *extra {
                ui.label("A line above");
            }
            super::super::prop_row(ui, "Notes", |ui| {
                ui.allocate_space(egui::vec2(20.0, 60.0));
            });
            super::super::hint(ui, "The notes hint.");
        },
        false,
    );
    h.run();
    h.run_steps(2);
    let before = super::book_growth(&h.ctx);
    assert!(before.is_some_and(|(tall, _)| tall > 50.0), "the row is tall: {before:?}");
    *h.state_mut() = true;
    h.run_steps(1);
    assert_eq!(super::book_len(&h.ctx), 1, "the same entry, no orphan");
    assert_eq!(super::book_growth(&h.ctx), before, "the height stays");
    let d = h.get_by_role_and_label(Role::Label, "Notes").accesskit_node().description();
    assert_eq!(d.as_deref(), Some("The notes hint."), "the hint stays on the frame of the change");
}

#[derive(Default)]
struct Ids {
    tip: bool,
    on: bool,
    id: Option<egui::Id>,
}

/// #6443: a control in a kit row keeps its id in a frame where the row
/// hands the kit a hover text and in one where it does not, so a control
/// that has the focus keeps it when the pointer comes onto its row.
#[test]
fn a_row_control_keeps_its_id_with_and_without_a_hover_text() {
    let mut h = Harness::builder().with_size(egui::Vec2::new(480.0, 80.0)).build_ui_state(
        |ui, s: &mut Ids| {
            let tip = s.tip.then_some("Help for the row");
            let (r, _) = super::row(ui, "Flood coolant", 200.0, tip, |ui| ui.checkbox(&mut s.on, "On"));
            s.id = Some(r.id);
        },
        Ids::default(),
    );
    h.run();
    let bare = h.state().id;
    let handed = super::TIPS_HANDED.with(std::cell::Cell::get);
    h.state_mut().tip = true;
    h.run();
    assert!(super::TIPS_HANDED.with(std::cell::Cell::get) > handed, "the row handed the kit its hover text");
    assert!(bare.is_some());
    assert_eq!(h.state().id, bare, "the check box keeps its id");
}
