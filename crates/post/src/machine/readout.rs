//! #6595: the one wording that every readout of an axis travel uses.
//! Provenance: our own reading of the stroke rule in `span` and `check`;
//! no outside source.
//!
//! A linear axis shows its stroke, the physical slide length that `span`
//! judges. The `-L..L` band that `check` judges is derived from it and
//! shown only as an explained detail, never as the travel itself. A
//! readout follows the check, never the other way round: only a stroke
//! that `check_span` judges is shown, and the check reads `stroke` itself.

use super::def::AxisLimits;

/// A number rounded to `places` decimals, without trailing zeros.
#[must_use]
pub fn trimmed(x: f64, places: usize) -> String {
    let s = format!("{x:.places$}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_owned() } else { s }
}

/// The length text of a stroke in millimetres: "147 mm".
fn mm(x: f64) -> String {
    format!("{} mm", trimmed(x, 3))
}

impl AxisLimits {
    /// The stroke that a readout shows for this axis, mm. `Some` only for
    /// the axes that `check_span` judges as a slide: a linear axis named
    /// X, Y or Z (the names `Machine::axis` finds, any case). `None` for a
    /// rotary, for U, V, W and for an axis that states no stroke: no
    /// readout may claim a limit that no check enforces.
    #[must_use]
    pub fn shown_stroke(&self) -> Option<f64> {
        let judged = ["X", "Y", "Z"].iter().any(|n| self.name.eq_ignore_ascii_case(n));
        if self.rotary || !judged { None } else { self.stroke }
    }

    /// The short readout: "stroke 147 mm" for an axis with a shown stroke.
    /// Otherwise the stated range is named as what it is: the turning range
    /// of a rotary, or the program band of a linear axis without a shown
    /// stroke.
    #[must_use]
    pub fn readout(&self) -> String {
        self.readout_with(mm)
    }

    /// [`Self::readout`] with the length text made by `show` (a display
    /// unit, for example), given a length in mm.
    #[must_use]
    pub fn readout_with(&self, show: impl Fn(f64) -> String) -> String {
        if let Some(s) = self.shown_stroke() {
            return format!("stroke {}", show(s));
        }
        match (self.travel, self.rotary) {
            (Some((lo, hi)), true) => format!("turning range {} .. {} deg", trimmed(lo, 3), trimmed(hi, 3)),
            (Some((lo, hi)), false) => {
                format!("program band {} .. {} from the work origin", trimmed(lo, 3), show(hi))
            }
            (None, _) => "not stated".to_owned(),
        }
    }

    /// The explained detail: what the derived band means for a check.
    /// Empty when no stroke is shown.
    #[must_use]
    pub fn readout_detail(&self) -> String {
        self.readout_detail_with(mm)
    }

    /// [`Self::readout_detail`] with the length text made by `show`.
    #[must_use]
    pub fn readout_detail_with(&self, show: impl Fn(f64) -> String) -> String {
        let Some(s) = self.shown_stroke() else { return String::new() };
        let s = show(s);
        format!("from the work origin: up to {s} either way; one program spans at most {s}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::Machine;

    fn named(name: &str, rotary: bool, travel: Option<(f64, f64)>, stroke: Option<f64>) -> AxisLimits {
        AxisLimits { name: name.into(), rotary, travel, stroke, ..Default::default() }
    }
    fn ax(rotary: bool, travel: Option<(f64, f64)>, stroke: Option<f64>) -> AxisLimits {
        named("Z", rotary, travel, stroke)
    }

    #[test]
    fn a_stroke_axis_reads_as_its_stroke_not_as_twice_it() {
        let z = ax(false, Some((-147.0, 147.0)), Some(147.0));
        assert_eq!(z.readout(), "stroke 147 mm");
        assert!(!z.readout().contains("-147"));
        assert!(z.readout_detail().contains("up to 147 mm either way"));
        assert!(z.readout_detail().contains("spans at most 147 mm"));
    }

    #[test]
    fn axes_without_a_stroke_name_their_range() {
        assert_eq!(ax(false, Some((-5.0, 9.0)), None).readout(), "program band -5 .. 9 mm from the work origin");
        assert_eq!(ax(true, Some((-90.0, 90.0)), None).readout(), "turning range -90 .. 90 deg");
        assert_eq!(ax(false, None, None).readout(), "not stated");
        assert_eq!(ax(false, None, None).readout_detail(), "");
    }

    #[test]
    fn a_rotary_never_shows_a_stroke() {
        assert_eq!(ax(true, None, Some(30.0)).shown_stroke(), None);
    }

    #[test]
    fn only_the_axes_that_the_span_check_judges_show_a_stroke() {
        // A linear U, V or W with a stroke is parsed, but no check judges it.
        for n in ["U", "V", "W", "B"] {
            let a = named(n, false, None, Some(300.0));
            assert_eq!(a.shown_stroke(), None, "{n}");
            assert_eq!(a.readout_detail(), "", "{n}");
            assert!(!a.readout().contains("stroke"), "{n}");
        }
        for n in ["X", "y", "Z"] {
            assert_eq!(named(n, false, None, Some(300.0)).shown_stroke(), Some(300.0), "{n}");
        }
    }

    #[test]
    fn every_shown_stroke_is_one_that_the_check_finds() {
        let m = Machine {
            axes: ["x", "Y", "Z", "W", "A"].iter().map(|n| named(n, *n == "A", None, Some(100.0))).collect(),
            ..Default::default()
        };
        for a in &m.axes {
            if a.shown_stroke().is_some() {
                assert!((0..3).any(|k| m.axis(k).is_some_and(|f| std::ptr::eq(f, a))), "{}", a.name);
            }
        }
        assert_eq!(m.axes.iter().filter(|a| a.shown_stroke().is_some()).count(), 3);
    }

    #[test]
    fn a_length_is_rounded_and_never_shows_float_dust() {
        let z = ax(false, None, Some(19.7 * 25.4));
        assert_eq!(z.readout(), "stroke 500.38 mm");
        assert_eq!(trimmed(0.5, 3), "0.5");
        assert_eq!(trimmed(147.0, 3), "147");
    }
}
