//! The machine and the post of a setup, one line each, and the titles of the
//! parts of the Setup home that came from the old Settings page (#1440): how
//! the part sits, and the workholding limit of a turning setup. Machine and
//! post are chosen in their own windows (#6570, #6571).
//!
//! Provenance: our own layout over the `layout` form helpers; no vendor
//! material.

use egui::Ui;

use crate::state::State;

/// How the part sits in the setup (in the Work zero group).
pub(super) const ORIENTATION: &str = "Part orientation";
/// The workholding limit, drawn for a turning setup (or one that states a limit).
pub(super) const HOLDING_GROUP: &str = "Largest speed";
/// The one line under "Part orientation" saying what the group does.
pub(super) const ORIENT_HELP: &str = "How the part sits in this setup; each way has its own Apply.";

/// A machine or post name as a row shows it: no bracketed control, and not
/// the `maker` that a name starts with ("Fehlmann Picomax 55" reads "Picomax
/// 55"; "TURNING CENTER 2-AXIS" and "no post yet" keep each word). A file of
/// the user reads as its file name. A post that is gone keeps its "missing".
fn short_name(words: &str, maker: &str) -> String {
    let path = std::path::Path::new(words);
    if path.is_absolute()
        && let Some(file) = path.file_name()
    {
        return file.to_string_lossy().into_owned();
    }
    if words.ends_with("missing)") {
        return words.to_owned();
    }
    let base = words.split(" (").next().unwrap_or(words).trim();
    match base.split_once(' ') {
        Some((first, rest)) if !maker.is_empty() && first.eq_ignore_ascii_case(maker) => rest.trim().to_owned(),
        _ => base.to_owned(),
    }
}

/// `name` as it fits the rest of the row: the middle goes, as the end of an
/// own name ("... copy 2.cps") tells two of them apart.
fn cut_in_the_middle(ui: &Ui, name: &str) -> String {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let room = ui.available_width();
    let fits = |t: &str| ui.painter().layout_no_wrap(t.to_owned(), font.clone(), egui::Color32::PLACEHOLDER).size().x <= room;
    if fits(name) {
        return name.to_owned();
    }
    let chars: Vec<char> = name.chars().collect();
    let cut = |keep: usize| -> String {
        let tail = keep / 2;
        let head = chars.iter().take(keep - tail);
        head.chain(std::iter::once(&'\u{2026}')).chain(chars.iter().skip(chars.len().saturating_sub(tail))).collect()
    };
    // The most characters that fit, by halves.
    let (mut fit, mut not) = (0, chars.len());
    while not > fit + 1 {
        let half = fit + (not - fit) / 2;
        if fits(&cut(half)) { fit = half } else { not = half }
    }
    cut(fit)
}

#[cfg(test)]
#[test]
fn a_short_name_drops_the_maker_only() {
    assert_eq!(short_name("Fehlmann Picomax 55 (iTNC 530)", "Fehlmann"), "Picomax 55");
    assert_eq!(short_name("TURNING CENTER 2-AXIS", ""), "TURNING CENTER 2-AXIS");
    assert_eq!(short_name("no post yet", ""), "no post yet");
    assert_eq!(short_name("Haas (built-in)", ""), "Haas");
    assert_eq!(short_name("Old (built-in, missing)", ""), "Old (built-in, missing)");
    let file = std::env::temp_dir().join("Haas copy (2).cps");
    assert_eq!(short_name(&file.display().to_string(), ""), "Haas copy (2).cps");
}

/// #6570: the setup's machine and post, one line each, with "Change..." that
/// opens the window of that choice. A summary, not a picker: no command.
pub(super) fn summary_rows(ui: &mut Ui, state: &mut State, name: &str) {
    let ctx = Some(name).filter(|n| !n.is_empty());
    let mount = camcraft_app::setup_mount::machine_of(&state.world, ctx);
    let maker = mount.1.as_ref().map(|m| m.vendor.trim().to_owned()).unwrap_or_default();
    let machine = camcraft_app::setup_mount::machine_label(&mount);
    let post = super::panes::status_chips::setup_post_words(&state.world, ctx);
    let mut open = None;
    for (which, words, maker) in [("Machine", machine, maker.as_str()), ("Post", post, "")] {
        // The value first, "Change..." at the end of the row; the short name (the
        // group header has the long one), the whole name in the hover.
        let clicked = super::layout::prop_row(ui, which, |ui| {
            // The link takes its place first: a long name is cut, never the
            // way to change it.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let change = ui.link("Change...").on_hover_text(format!("Open the {which} window for {name}"));
                let clicked = super::fields::named(change, &format!("Change {which}")).clicked();
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let shown = cut_in_the_middle(ui, &if words == super::panes::status_chips::NO_POST { words.clone() } else { short_name(&words, maker) });
                    ui.label(shown).on_hover_text(&words);
                });
                clicked
            })
            .inner
        });
        if clicked {
            open = Some(which);
        }
    }
    match open {
        Some("Machine") => state.open_machines_window(name),
        Some(_) => state.open_post_window(name),
        None => {}
    }
}
