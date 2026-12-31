//! The line of a library page whose own file could not be read: what it is,
//! that the file stays as it was, and its name. The folder and the reason of
//! the reader stand in the hover (coordinator, 23 Dec: the reason alone is a
//! developer's sentence and names no file).
//! Provenance: our own words; no vendor material.

use std::path::Path;

use egui::Ui;
use solidcraft_ui_kit::{StatusTone, status_line};

/// "My fixtures could not be read. Your file is unchanged: fixtures.camfixtures".
#[must_use]
pub(crate) fn words(what: &str, file: Option<&Path>, why: &str) -> String {
    match file.and_then(Path::file_name) {
        Some(name) => format!("{what} could not be read. Your file is unchanged: {}", name.to_string_lossy()),
        None => format!("{what} could not be read: {why}"),
    }
}

/// The folder of the file, then why it does not read.
#[must_use]
pub(crate) fn hover(file: Option<&Path>, why: &str) -> String {
    match file.and_then(Path::parent) {
        Some(folder) => format!("Folder: {}\n{why}", folder.display()),
        None => why.to_owned(),
    }
}

pub(crate) fn line(ui: &mut Ui, what: &str, file: Option<&Path>, why: &str) {
    status_line(ui, &words(what, file, why), StatusTone::Error).on_hover_text(hover(file, why));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_names_the_file_and_the_hover_has_the_folder_and_the_reason() {
        let file = Path::new("home").join("lib").join("fixtures.camfixtures");
        let why = "not a fixture library: no \"format\"";
        assert_eq!(words("My fixtures", Some(&file), why), "My fixtures could not be read. Your file is unchanged: fixtures.camfixtures");
        let more = hover(Some(&file), why);
        assert!(more.contains("lib") && more.contains(why) && !more.contains("fixtures.camfixtures"), "{more}");
        assert_eq!(words("My tools", None, "no home folder"), "My tools could not be read: no home folder");
    }
}
