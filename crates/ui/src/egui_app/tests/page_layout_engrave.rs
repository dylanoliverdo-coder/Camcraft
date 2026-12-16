//! #7195: the Engrave page with its text form open, laid out. The form's
//! rows stack under the Source row and above Generate, inside the
//! Properties leaf, and its actions are reachable.
//! Gate map: covers ui::egui_app (engrave_text, op_page header).
//! Provenance: our own layout test over our own shell; no HSMWorks
//! material involved.

use super::engrave_text::{choose_source, new_engrave, shell};
use super::fit_rule::assert_page_reachable;
use super::page_layout::assert_page_layout;
use crate::egui_app::engrave_text::NEW_TEXT;

#[test]
fn layout_page_engrave_text() {
    let mut h = shell();
    let op = new_engrave(&mut h);
    choose_source(&mut h, "Stock", NEW_TEXT);
    let heading = format!("Operation: {op}");
    let rows = [
        heading.as_str(),
        "Source",
        "Typed text",
        "Text",
        "Cap height",
        "Letter spacing",
        "Stock X",
        "Stock Y",
        "Angle (deg)",
        "Pick on stock",
        "Engrave this text",
        "Generate",
    ];
    assert_page_layout(&h, "Engrave text", &rows);
    assert_page_reachable(&mut h, "Engrave text", &["Engrave this text", "Close text", "Generate"]);
}
