//! Navigation for a CamCraft guide, using the existing form controls (#4566)
//! and the shared action bar (#4835).

use egui::{Label, RichText, Sense, Ui};

pub(crate) enum Direction {
    Back,
    Next,
    Cancel,
    Finish,
}

/// Draw the modal title with the theme's readable text ink. The step
/// heading still owns focus.
pub(crate) fn modal_title(ui: &mut Ui, title: &str) {
    let ink = super::super::theme::current().text;
    super::list_row(ui, RichText::new(title).strong().color(ink));
}

/// Give each step a visible, focusable name without changing the guide's draft.
pub(crate) fn heading(ui: &mut Ui, index: usize, total: usize, name: &str, focus: bool) {
    let text = RichText::new(format!("Step {index} of {total}: {name}")).heading();
    let label = ui.add(Label::new(text).sense(Sense::focusable_noninteractive()));
    if focus {
        label.request_focus();
    }
}

/// The guide's navigation: the "not yet" reason as a neutral hint (it is
/// a hint, not a refusal: the error ink stays for a failed Finish), then
/// the action bar with Next / Finish as the primary action (#4835).
pub(crate) fn navigation(
    ui: &mut Ui,
    first: bool,
    last: bool,
    blocked: Option<&str>,
) -> Option<Direction> {
    if let Some(why) = blocked {
        hint(ui, why);
    }
    navigation_bar(ui, first, last, blocked)
}

/// The neutral "not yet" reason above the buttons.
pub(crate) fn hint(ui: &mut Ui, why: &str) {
    let t = super::super::theme::current();
    ui.add(Label::new(RichText::new(why).color(t.text_dim)).wrap());
}

/// The action bar alone, for a guide that reserves its own hint area (#5393).
pub(crate) fn navigation_bar(
    ui: &mut Ui,
    first: bool,
    last: bool,
    blocked: Option<&str>,
) -> Option<Direction> {
    let t = super::super::theme::current();
    let forward = if last { "Finish" } else { "Next" };
    let actions = [
        super::Action {
            label: "Back",
            kind: super::ActionKind::Secondary,
            enabled: !first,
            hint: None,
            why_not: Some("This is the first step."),
        },
        super::Action { label: forward, kind: super::ActionKind::Primary, enabled: blocked.is_none(), hint: None, why_not: blocked },
        super::Action { label: "Cancel", kind: super::ActionKind::Secondary, enabled: true, hint: None, why_not: None },
    ];
    // No destructive action here, so the danger ink is never painted.
    let inks = super::BarInks { danger: t.text };
    match super::action_bar(ui, &actions, &inks)? {
        0 => Some(Direction::Back),
        1 if last => Some(Direction::Finish),
        1 => Some(Direction::Next),
        _ => Some(Direction::Cancel),
    }
}
