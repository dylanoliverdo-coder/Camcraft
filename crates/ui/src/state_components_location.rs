//! #5396: where the "My library" file lives. The folder is a preference;
//! a change checks the new place first and never drops the old library:
//! the old file is not touched, and a new place without a file gets a
//! copy of the library that is in force.
//! Provenance: our own design from issue #5396; no HSMWorks material.

use std::path::PathBuf;

use camcraft_app::component_library::store;

use super::State;

impl State {
    /// Move My library to `dir`, or back to the default folder (`None`).
    /// Refused by name, with the old place kept, when `dir` is not an
    /// absolute folder, holds a library file that is not read, or cannot
    /// take the copy of the current library.
    pub(crate) fn set_library_location(&mut self, dir: Option<PathBuf>) -> Result<String, String> {
        let fail = |why: String| format!("My library location not changed: {why}");
        let Some(dir) = dir else {
            self.component_lib.custom = None;
            self.reload_component_library();
            self.persist_prefs();
            return Ok("My library is back in the default folder".to_owned());
        };
        if !dir.is_absolute() {
            return Err(fail(format!("{} is not an absolute path", dir.display())));
        }
        if !dir.is_dir() {
            return Err(fail(format!("{} is not a folder that exists", dir.display())));
        }
        let target = store::library_path(&dir);
        if target.exists() {
            store::load(&target).map_err(|e| fail(format!("the library file there is not read: {e}")))?;
        } else {
            // Copy the library in force, so the move loses nothing. The
            // built-ins are not saved; only the user's own entries are.
            let now = self.component_library();
            let mine: Vec<_> = match &now.path {
                Some(p) => store::load(p).map_err(|e| fail(format!("the current library is not read: {e}")))?,
                None => Vec::new(),
            };
            store::save(&target, &mine).map_err(|e| fail(format!("the copy is not written: {e}")))?;
        }
        self.component_lib.custom = Some(dir);
        self.reload_component_library();
        self.persist_prefs();
        Ok(format!("My library is now {}", target.display()))
    }
}

#[cfg(test)]
mod tests {
    use camcraft_app::component_library::store;
    use camcraft_app::prefs;

    use crate::state::State;

    fn temp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("camcraft-5396-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("temp folder");
        d
    }

    #[test]
    fn a_changed_location_is_read_and_kept_over_a_restart() {
        let (old, new, cfg) = (temp("old"), temp("new"), temp("cfg").join(prefs::FILE_NAME));
        let mut s = State::new();
        s.load_prefs_from(cfg.clone());
        s.component_lib.dir = Some(old.clone());
        assert!(s.component_library().path.as_deref() == Some(store::library_path(&old).as_path()));
        s.component_lib.dir = None;
        s.component_lib.custom = Some(old.clone());
        assert!(s.set_library_location(Some(new.clone())).is_ok());
        assert!(store::library_path(&new).exists(), "the copy of the old library is written");
        assert_eq!(s.component_library().path, Some(store::library_path(&new)));
        let mut again = State::new();
        again.load_prefs_from(cfg);
        assert_eq!(again.component_library().path, Some(store::library_path(&new)), "restart keeps it");
    }

    #[test]
    fn a_bad_location_is_refused_by_name_and_the_old_one_stays() {
        let (old, bad) = (temp("keep"), temp("bad"));
        std::fs::write(store::library_path(&bad), "not a library").expect("bad file");
        let mut s = State::new();
        s.component_lib.custom = Some(old.clone());
        let e = s.set_library_location(Some(bad)).expect_err("refused");
        assert!(e.contains("My library location not changed"), "{e}");
        let e2 = s.set_library_location(Some(old.join("missing"))).expect_err("refused");
        assert!(e2.contains("not a folder that exists"), "{e2}");
        assert_eq!(s.component_lib.custom, Some(old), "the old place stays");
    }
}
