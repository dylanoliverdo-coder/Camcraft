//! What stands in the way of the spindle nose (#10179) and of the straight way up of a tilted tool (#9847), and the words of the two
//! findings. Provenance: our own names for the verify laws.

use core::fmt::{Formatter, Result};

/// What the straight way up of a tilted tool meets (#9847).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum InTheWay {
    Part,
    Stock,
    Fixture,
    /// The tool or a shape cannot be read: never taken as clear.
    NotJudged,
    /// What the rotaries of the machine turn cannot be read, so up is not known.
    PoseNotRead,
    /// The machine says it, and this check does not read a rotary on that line.
    LineNotRead,
}

/// The words of [`super::Warning::NoseInStock`].
pub(super) fn nose_in_stock(f: &mut Formatter<'_>, at: usize, short_mm: f64, near: bool) -> Result {
    // Rounded up: the number is a way out, so it is never 0.
    let mm = ((short_mm * 10.0 - 1e-6).ceil() / 10.0).max(0.1);
    let met = if near {
        format!("is too close to the stock that still stands to be judged clear ({mm:.1} mm under its top)")
    } else {
        format!("goes {mm:.1} mm into the stock that still stands")
    };
    write!(
        f,
        "the spindle nose {met}, from move {at}: use a tool that is at least {mm:.1} mm longer from its tip to the spindle nose, or \
         cut that stock away with an operation before this one"
    )
}

/// The words of [`super::Warning::TiltedRetract`].
pub(super) fn way_up(f: &mut Formatter<'_>, at: usize, what: InTheWay, tilt_deg: f64, raise_clears: bool) -> Result {
    // Where nothing was read, no clearance height is a way out.
    let met = match what {
        InTheWay::Part => "goes through the part",
        InTheWay::Stock => "goes through the stock that stands",
        InTheWay::Fixture => "strikes a fixture",
        InTheWay::NotJudged => {
            return write!(
                f,
                "the Z retract after move {at} goes straight up with the head still at {tilt_deg:.1} degrees, and it cannot be \
                 judged, because the tool, the part, the stock or a fixture cannot be read: check them, then generate again"
            );
        }
        InTheWay::PoseNotRead => {
            return write!(
                f,
                "the Z retract after move {at} goes straight up while the head still leans, and it cannot be judged, because the \
                 machine does not say in full what its rotaries turn: load the machine again, or correct its machine file"
            );
        }
        InTheWay::LineNotRead => {
            return write!(
                f,
                "the Z retract after move {at} goes straight up while the head still leans, and it cannot be judged, because this \
                 check does not read the line that the table of this machine turns about: give the operation a direction that \
                 the head reaches with the table at 0"
            );
        }
    };
    let below = if tilt_deg > 90.0 { ", past upright, so the tool comes from below" } else { "" };
    write!(
        f,
        "the Z retract after move {at} goes straight up with the head still at {tilt_deg:.1} degrees{below}, and it {met}: {}",
        if raise_clears {
            "raise the clearance height, so that the tool goes further out along its axis first"
        } else {
            "a clearance height that is larger by the size of the work does not clear it, so end the operation at a smaller head angle, or turn the part with a table"
        }
    )
}

#[cfg(test)]
mod tests {
    use super::super::{Warning, fold_warnings_located};
    use super::*;

    /// #10179: the length that the text asks for is never under the length that is missing.
    #[test]
    fn a_nose_in_the_stock_asks_for_a_tool_that_is_long_enough() {
        let text = |short_mm, near| Warning::NoseInStock { at: 4, short_mm, near }.to_string();
        assert_eq!(
            text(22.0, false),
            "the spindle nose goes 22.0 mm into the stock that still stands, from move 4: use a tool that is at least 22.0 mm longer from its \
             tip to the spindle nose, or cut that stock away with an operation before this one"
        );
        assert!(text(22.01, false).contains("at least 22.1 mm longer"));
        assert!(text(1e-9, true).contains("at least 0.1 mm longer") && !text(1e-9, true).contains("0.0 mm"));
        assert!(text(3.0, true).starts_with("the spindle nose is too close to the stock that still stands to be judged clear (3.0 mm under its top), from"));
        assert!(Warning::NoseInStock { at: 4, short_mm: 3.0, near: true }.blocks_post());
    }

    /// #9727, #10179: a turn of the head, a nose in the stock and each way up of #9847 are findings of their own.
    #[test]
    fn a_head_turn_shares_no_line_with_a_way_up_or_a_nose_in_the_stock() {
        use InTheWay::{Fixture, LineNotRead, NotJudged, Part, PoseNotRead, Stock};
        let turn = |fixture| Warning::HeadTurnHit { at: 1, height_mm: 5.0, fixture, clear_mm: None };
        let nose = |near| Warning::NoseInStock { at: 1, short_mm: 5.0, near };
        let mut w = vec![turn(false), turn(true), nose(false), nose(true), Warning::ThreadBreakThroughGouge { at: 1 }];
        w.extend([Part, Stock, Fixture, NotJudged, PoseNotRead, LineNotRead].map(|what| Warning::TiltedRetract { at: 2, what, tilt_deg: 90.0, raise_clears: true }));
        let located = fold_warnings_located(&w);
        assert_eq!(located.len(), w.len(), "{located:?}");
    }
}
