//! #6595: the stroke row of the machine editor's axis list. It shows
//! "stroke N <unit>" for an axis whose stroke a check judges, with the
//! derived band as the hover text. The two strings are built when the
//! stroke, the axis or the unit changes and are read from the egui memory
//! on each other frame (crates/ui/AGENTS.md "Frame cost").
//! Provenance: our own layout; the wording is `AxisLimits::readout_with`.

use camcraft_app::machine::AxisLimits;
use camcraft_app::units::{self, Unit};
use egui::Ui;

use super::super::layout::list_row;

/// What the strings depend on. A name or rotary change changes `shown`.
#[derive(Clone, PartialEq)]
struct Key {
    shown: Option<u64>,
    inch: bool,
}

#[derive(Clone)]
struct Texts {
    key: Key,
    label: String,
    detail: String,
}

#[cfg(test)]
thread_local! {
    /// How many times this thread built the strings (a test reads it).
    pub(crate) static BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A length in the display unit, rounded, without trailing zeros.
fn shown(mm: f64, u: Unit) -> String {
    let s = units::len(mm, u, 3);
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_owned() } else { s };
    format!("{s} {}", u.suffix())
}

/// Draw the stroke row of axis `i`; nothing for an axis without a shown
/// stroke.
pub(super) fn stroke_row(ui: &mut Ui, a: &AxisLimits, i: usize, u: Unit) {
    let key = Key { shown: a.shown_stroke().map(f64::to_bits), inch: matches!(u, Unit::Inches) };
    if key.shown.is_none() {
        return;
    }
    let id = ui.make_persistent_id(("machine-stroke-row", i));
    let texts = match ui.data_mut(|d| d.get_temp::<Texts>(id)) {
        Some(t) if t.key == key => t,
        _ => {
            #[cfg(test)]
            BUILDS.with(|b| b.set(b.get() + 1));
            let t = Texts {
                key,
                label: a.readout_with(|x| shown(x, u)),
                detail: a.readout_detail_with(|x| shown(x, u)),
            };
            ui.data_mut(|d| d.insert_temp(id, t.clone()));
            t
        }
    };
    list_row(ui, texts.label).on_hover_text(texts.detail);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_shows_in_the_document_unit_without_float_dust() {
        assert_eq!(shown(19.7 * 25.4, Unit::Millimeters), "500.38 mm");
        assert_eq!(shown(500.38, Unit::Inches), "19.7 in");
        assert_eq!(shown(147.0, Unit::Millimeters), "147 mm");
    }
}
