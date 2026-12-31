//! The control of each changed field of a draft (`op_draft`): the count in the
//! footer, and the row that is marked when the document refuses the edits.
//! The kinds of the new page have their controls in its table; a tab page has
//! the common rows below, and a field without a row counts all the same.
//! Provenance: our own page law; no vendor material.

use camcraft_app::machining2d::GenError;

use crate::egui_app::layout::field_mark;
use crate::egui_app::op_page::table::{ChangedField, Field, page_of};
use crate::egui_app::op_tabs::{SEC_FEEDS, SEC_GEO, SEC_HEIGHTS, SEC_PASSES};

use super::Fields;
use super::merge::{AREA, COOLANT, SOURCE, SPINDLE, TOOL, changed_paths};

/// One control with edits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Mark {
    /// The row that takes the mark, with its section; `None` where the page
    /// has no single row for it.
    pub label: Option<&'static str>,
    pub section: Option<usize>,
    /// The changed fields behind the control.
    pub paths: Vec<String>,
}

/// The rows of the tab pages that a changed field names.
const ROWS: [(&str, &str, usize); 8] = [
    ("floor_stock", "Floor stock", SEC_HEIGHTS),
    ("side", "Side", SEC_GEO),
    ("stepdown", GenError::STEPDOWN_FIELD, SEC_HEIGHTS),
    ("stepover", "Stepover", SEC_PASSES),
    ("stock_to_leave", "Stock to leave", SEC_PASSES),
    ("tolerance", "Tolerance", SEC_PASSES),
    ("feed", "Feed", SEC_FEEDS),
    ("plunge_feed", "Plunge feed", SEC_FEEDS),
];

/// The rows of the heights carry these keys on every page.
const HEIGHTS: [(&str, &str); 5] = [
    ("clearance_z", GenError::CLEARANCE_FIELD),
    ("retract_z", GenError::RETRACT_FIELD),
    ("top_z", field_mark::TOP),
    ("cut_z", field_mark::CUT),
    ("bottom_z", GenError::BOTTOM_FIELD),
];

/// The controls that turn `from` into `to`, each once.
pub(super) fn changed(from: &Fields, to: &Fields) -> Vec<Mark> {
    let page = page_of(to.params.kind());
    let mut out: Vec<Mark> = Vec::new();
    for path in changed_paths(from, to) {
        let own = match path.as_str() {
            TOOL => Some((Field::Tool, "Tool", SEC_FEEDS)),
            SOURCE => Some((Field::Source, "Source", SEC_GEO)),
            AREA => Some((Field::Area, "Boundaries", SEC_GEO)),
            COOLANT => Some((Field::Coolant, "Coolant", SEC_FEEDS)),
            SPINDLE => Some((Field::Spindle, "Operation spindle speed", SEC_FEEDS)),
            _ => None,
        };
        let height = HEIGHTS.iter().find(|(p, _)| *p == path).map(|(_, label)| (*label, SEC_HEIGHTS));
        let row = height.or_else(|| match (page, own) {
            (Some(page), own) => {
                let field = own.map_or(ChangedField::Param(&path), |(field, ..)| ChangedField::Own(field));
                page.control(field).map(|(group, control)| (control.label, group.id.section()))
            }
            (None, Some((_, label, section))) => Some((label, section)),
            (None, None) => ROWS.iter().find(|(p, ..)| *p == path).map(|(_, label, section)| (*label, *section)),
        });
        let (label, section) = row.unzip();
        match out.iter_mut().find(|m| label.is_some() && m.label == label) {
            Some(mark) => mark.paths.push(path),
            None => out.push(Mark { label, section, paths: vec![path] }),
        }
    }
    out
}
