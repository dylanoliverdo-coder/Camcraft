//! The words that SolidCraft's kit reads by id: the view compass's hover
//! text (#5963) and (#5953) the report card's Delete / Report / Copy
//! details and the viewport status's close and details buttons, and
//! (#5957) the Settings window's search field, its empty result, Restore
//! page defaults and the title bar's close button. This is
//! the shell's one catalog list: the kit keeps only the first list
//! installed, so every id the shell's kit widgets read is here. The kit has no text of its own for them (its host
//! installs the catalog), so without one a button reads its id. #5958: the
//! close button of the kit `Window`'s title row (`ui.close`: the Post
//! dialog, the tool library).
//! CamCraft installs a small English catalog of its own words. The kit
//! draws a Delete button on its report card and a close button on its
//! status pill and lets a host neither hide nor disable them; an issue
//! cannot be deleted or cleared, so those two ids say so in words (the
//! name a screen reader hears and the hover), and the status line says it
//! again on a click (`issues_card::draw_row`, `workspace::issues_fold`).
//! Provenance: our own words for the ids that the kit's public API asks
//! for; no SolidCraft catalog text copied.

use solidcraft_ui_text::Catalog;

/// The word of the kit window's close button (`ui.close`, #5958): its
/// AccessKit name. The tests find the button by it.
#[cfg(test)]
pub(crate) const KIT_CLOSE: &str = "Close";

/// The ids the view compass, the Issues card, its pill and the kit
/// window's title row ask for.
const ENGLISH: &str = r#"{
  "ui.view_compass_tip": "View from {axis}. Click again to reverse. Drag to orbit.",
  "ui.delete": "Delete - not available for issues",
  "ui.crash_card.report": "Report",
  "ui.crash_card.copy_details": "Copy details",
  "ui.viewport_status_clear": "{name} cannot be cleared",
  "ui.viewport_status_clear_hint": "Issues go when their cause is fixed",
  "ui.viewport_status_key": "Details of {name}",
  "prefs.search": "Search settings",
  "prefs.search_empty": "No setting matches",
  "prefs.restore_page_defaults": "Restore page defaults",
  "ui.close": "Close"
}"#;

static EN: Catalog = Catalog::new("en", "English", ENGLISH);
static CATALOGS: [&Catalog; 1] = [&EN];

/// Install the catalog before the kit reads its first message. The kit's
/// install is process-wide and keeps the first list.
pub(crate) fn ensure_installed() {
    solidcraft_ui_text::install(&CATALOGS);
}

#[cfg(test)]
mod tests {
    /// Every id that the shell's kit widgets draw (the compass tip, the
    /// report card's buttons, the status pill's buttons) reads as words,
    /// not as its id: one list holds them all.
    #[test]
    fn every_kit_id_we_draw_reads_as_a_word() {
        super::ensure_installed();
        for id in [
            "ui.view_compass_tip",
            "ui.delete",
            "ui.crash_card.report",
            "ui.crash_card.copy_details",
            "ui.viewport_status_clear",
            "ui.viewport_status_clear_hint",
            "ui.viewport_status_key",
            "prefs.search",
            "prefs.search_empty",
            "prefs.restore_page_defaults",
            "ui.close",
        ] {
            let text = solidcraft_ui_text::format(id, &[("name", "Issues"), ("axis", "Z")]);
            assert!(!text.is_empty() && text != id && !text.starts_with("ui."), "{id} reads as its id: {text}");
        }
    }

    #[test]
    fn the_kit_reads_our_words_for_its_ids() {
        super::ensure_installed();
        assert_eq!(solidcraft_ui_text::tr_by_id("ui.close"), super::KIT_CLOSE);
        assert_eq!(solidcraft_ui_text::tr_by_id("ui.crash_card.report"), "Report");
        assert_eq!(solidcraft_ui_text::tr_by_id("ui.delete"), "Delete - not available for issues");
        assert_eq!(solidcraft_ui_text::format("ui.viewport_status_clear", &[("name", "Issues")]), "Issues cannot be cleared");
        let hint = solidcraft_ui_text::format("ui.viewport_status_clear_hint", &[("name", "Issues")]);
        assert!(!hint.contains("Esc"), "no key is wired: {hint}");
    }
}
