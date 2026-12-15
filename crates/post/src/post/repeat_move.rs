//! A straight move that ends where the tool already stands is not given to
//! the post script, so no post writes the same point twice (#3454).
//! Provenance: RS-274 / ISO 6983 absolute positioning (a block that commands
//! the current position commands no motion). No vendor material.
//!
//! The rule is in the engine, not in the output text: a script that never
//! sees the move keeps its modal words true. It is narrow on purpose:
//! - an arc is always given to the script (equal ends can be a full turn);
//! - the last move must have written a line, and no other record can stand
//!   between the two moves (compensation, torch, cycle, section, parameter);
//! - a rapid repeats only a rapid, and a cut only a cut. The first feed at
//!   the end point of a rapid stays, so a script can still refuse it.

use super::cnc::MoveRec;
use crate::cl::MoveKind;
use serde_json::Value;
use std::collections::BTreeMap;

type Extra = Option<BTreeMap<String, Value>>;

#[derive(PartialEq)]
struct Stand {
    rapid: bool,
    /// X Y Z in grid steps (see `Written::per_mm`).
    grid: [f64; 3],
    abc: Option<[f64; 3]>,
    /// What the trunnion pass added to the record (#3590).
    extra: Extra,
}

/// The end of the last move that the script wrote.
pub(super) struct Written {
    /// Steps for each millimetre. Inch output: 0.0001 in, the least digit.
    /// Millimetre output: 1 nm, so only float noise is the same point (a
    /// lathe writes diameters, and half a micrometre can show there).
    per_mm: f64,
    last: Option<Stand>,
}

impl Written {
    pub(super) fn new(inch: bool) -> Self {
        let per_mm = if inch { 10_000.0 / 25.4 } else { 1_000_000.0 };
        Self { per_mm, last: None }
    }

    fn stand(&self, m: &MoveRec, extra: Option<&Extra>) -> Option<Stand> {
        let grid = [m.x, m.y, m.z].map(|v| (v * self.per_mm).round());
        grid.iter().all(|v| v.is_finite()).then(|| Stand {
            rapid: m.kind == MoveKind::Rapid,
            grid,
            abc: m.abc,
            extra: extra.cloned().flatten(),
        })
    }

    /// Whether `m` commands what the last written move already did.
    pub(super) fn repeats(&self, m: &MoveRec, extra: Option<&Extra>) -> bool {
        m.center.is_none() && self.last.is_some() && self.stand(m, extra) == self.last
    }

    /// The script saw `m`; `wrote` says that it added a line. A move that
    /// wrote nothing (a cycle's own chain) leaves nothing to repeat.
    pub(super) fn saw(&mut self, m: &MoveRec, extra: Option<&Extra>, wrote: bool) {
        self.last = if wrote { self.stand(m, extra) } else { None };
    }

    /// A record that is not a move: the next move is given to the script.
    pub(super) fn clear(&mut self) {
        self.last = None;
    }
}
