//! The native file pickers the app state opens: a model, a project, a machine, a post, a theme, and the save pickers for a project and an NC program. Split from `state.rs` along that seam (#987 source budget); structure only.
//!
//! Provenance: our own dialog wiring over `crate::file_dialog`; the file
//! formats each filter names are cited where they are read.

use std::path::{Path, PathBuf};

pub(super) fn pick_mesh_file() -> Option<PathBuf> {
    mesh_dialog().pick_file()
}

/// The model picker's filters - the native dialog and the browser's
/// async picker (#31) ask with the same one.
pub(super) fn mesh_dialog() -> crate::file_dialog::FileDialog {
    // STEP arrives tessellated through truck (mesh, not B-rep).
    // #1876: the model files of this build (`model_files`).
    crate::file_dialog::FileDialog::new().add_filter("Mesh", &crate::model_files::extensions())
}

/// #7166: both the `.cc` name and the old `.camproj` name open.
pub(super) fn project_dialog() -> crate::file_dialog::FileDialog {
    crate::file_dialog::FileDialog::new().add_filter("CamCraft Project", &camcraft_app::project::extension::EXTENSIONS)
}

pub(super) fn pick_machine_file(user_dir: Option<&std::path::Path>) -> Option<PathBuf> {
    // The `.mch` layout is the machine-definition JSON format we reuse
    // by user instruction (M2.3 C); the filter just names it. #2358: it
    // opens in the user machines folder when that exists.
    let dialog = crate::file_dialog::FileDialog::new().add_filter("Machine Definition", &["mch"]);
    match crate::egui_app::machines_pane::dialog_start(user_dir) {
        Some(dir) => dialog.set_directory(dir),
        None => dialog,
    }
    .pick_file()
}

pub(super) fn pick_post_file() -> Option<PathBuf> {
    // The `.cps` script format is the one we reuse by user instruction
    // (M3.3 A) - plain JavaScript, the user's own; the filter names it.
    crate::file_dialog::FileDialog::new()
        .add_filter("Post Script", &["cps"])
        .pick_file()
}

pub(super) fn pick_theme_file() -> Option<PathBuf> {
    // `.json` is OUR OWN `camcraft-theme/1` format (M6.1 B) - the
    // filter names it; the selection-time parse decides it. The dialog
    // opens on the discovered folder (`theme_dir`, M13.3) when there is
    // one; `State::new` already said so on the status line when not.
    let mut dialog = crate::file_dialog::FileDialog::new().add_filter("CamCraft Theme", &["json"]);
    if let Ok(dir) = crate::theme_dir::from_process() {
        dialog = dialog.set_directory(dir);
    }
    dialog.pick_file()
}

/// The Save As picker. #7166: it offers the `.cc` name (an opened
/// `job.camproj` offers `job.cc`); a plain Save of an opened file does not
/// come here and keeps its name. A name typed without an extension gets
/// `.cc`.
pub(crate) fn save_project_dialog(current: Option<&Path>) -> Option<PathBuf> {
    use camcraft_app::project::extension;
    let mut dialog = crate::file_dialog::FileDialog::new().add_filter("CamCraft Project", &extension::EXTENSIONS);
    if let Some(parent) = current.and_then(Path::parent) {
        dialog = dialog.set_directory(parent);
    }
    let filename = extension::save_as_name(current.and_then(Path::file_name).and_then(|name| name.to_str()));
    dialog.set_file_name(&filename).save_file().map(extension::with_default_extension)
}

/// Open the save-file picker for a single-program NC export with dialect extension (#258).
pub(crate) fn save_program_dialog(target: &crate::post_file::PostTarget, ext: &str) -> Option<PathBuf> {
    let mut dialog = crate::file_dialog::FileDialog::new().add_filter("NC Program", &[ext]);
    if let Some(dir) = &target.dir {
        dialog = dialog.set_directory(dir);
    }
    dialog.set_file_name(&target.file_name).save_file()
}
