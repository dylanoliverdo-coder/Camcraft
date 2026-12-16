//! The project save on the State: File > Save and Save As write the document
//! to a path, behind the read-only refusal (#3609), the changed-on-disk guard
//! (#3608) and the relative model link rebase (#3691). Moved out of
//! `state.rs` to keep that file within its size budget (#5335).
//! Provenance: our own design and code.

use std::path::PathBuf;

use camcraft_app::project;

use super::State;

impl State {
    pub(crate) fn save_project_path(&mut self, path: PathBuf) {
        if self.refuse_read_only_save(&path) {
            return;
        }
        // #3608: when the file on disk changed after the open or the last
        // save, the save waits for the Overwrite prompt; nothing is written.
        if !self.may_save_over(&path) {
            return;
        }
        // #3691: a save into another folder keeps relative model links on
        // their files (one history step, undone when the save fails).
        let (saved, rebased) = camcraft_app::commands::model_link_rebase::save_rebased(
            &self.world,
            &mut self.history,
            self.project_path.as_deref(),
            &path,
            |w| project::save(w, &path),
        );
        if rebased > 0 {
            self.doc_version += 1;
        }
        match saved {
            Ok(()) => {
                // What is on disk now matches the history position (#107).
                self.history.mark_clean();
                self.clear_reason("Save");
                self.save_guard.stamp = camcraft_app::project::DiskStamp::of(&path);
                *self.status = match rebased {
                    0 => format!("saved {}", path.display()),
                    n => format!("saved {} - {n} relative model link(s) written again for the new folder", path.display()),
                };
                self.note_recent(camcraft_app::recent::RecentKind::Project, &path);
                self.project_path = Some(path);
                self.project_read_only = false;
            }
            Err(err) => self.fail("Save", "save failed", err.to_string()),
        }
    }
}
