//! The law an NC-program finding comes from (#2218, #6030).
//! Provenance: our own names for the verify and machine laws the program hits.

/// The law a finding comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NcFindingKind {
    /// A cutting move in the target model.
    Gouge,
    /// A rapid move in the target model.
    RapidInPart,
    /// A rapid move in the remaining stock.
    RapidInStock,
    /// A rapid the station budget did not finish (#6030).
    RapidNotJudged,
    /// The shank or holder in the target model.
    Body,
    /// The tool, holder or spindle in a fixture or the table.
    Fixture,
    /// A machine limit: travel, feed, spindle speed, tool size.
    Machine,
    /// Any other path law.
    Path,
}

