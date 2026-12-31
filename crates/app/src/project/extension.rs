//! The file name extension of a project (#7166). A new project saves as
//! `.cc`; a file with the old `.camproj` name still opens, and a plain Save
//! keeps the name that the user opened. Both names hold the same content:
//! the extension is only a name, the format does not change.
//! Provenance: our own naming decision over our own file format; no
//! HSMWorks material.

use std::path::{Path, PathBuf};

/// The extension that a new project saves with, lower case, no dot.
pub const EXTENSION: &str = "cc";

/// The old extension, lower case, no dot. It still opens and saves.
pub const LEGACY_EXTENSION: &str = "camproj";

/// Each extension that opens as a project, the current one first (the
/// order of a file dialog's filter).
pub const EXTENSIONS: [&str; 2] = [EXTENSION, LEGACY_EXTENSION];

/// `true` when `ext` (no dot, any case) names a project file.
#[must_use]
pub fn is_project_extension(ext: &str) -> bool {
    EXTENSIONS.iter().any(|known| ext.eq_ignore_ascii_case(known))
}

/// `true` when the path ends in a project extension (any case).
#[must_use]
pub fn is_project_path(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()).is_some_and(is_project_extension)
}

/// The file name that Save As offers for a document named `current`: the
/// same stem with `.cc`, so an opened `job.camproj` offers `job.cc`. No
/// name, or an empty stem, offers `untitled.cc`.
#[must_use]
pub fn save_as_name(current: Option<&str>) -> String {
    let name = current.unwrap_or_default().trim();
    let stem = match name.rsplit_once('.') {
        Some((stem, ext)) if is_project_extension(ext) => stem,
        _ => name,
    };
    let stem = if stem.trim_matches('.').is_empty() { "untitled" } else { stem };
    format!("{stem}.{EXTENSION}")
}

/// The path a save writes: `path` as given when it has an extension, else
/// `path` with `.cc` added (a name typed without one).
#[must_use]
pub fn with_default_extension(path: PathBuf) -> PathBuf {
    if path.extension().is_some() {
        path
    } else {
        path.with_extension(EXTENSION)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_names_are_projects_in_any_case() {
        assert!(is_project_path(Path::new("job.cc")));
        assert!(is_project_path(Path::new("job.CAMPROJ")));
        assert!(is_project_path(Path::new("dir/job.camproj")));
        assert!(!is_project_path(Path::new("job.stl")));
        assert!(!is_project_path(Path::new("job")));
    }

    #[test]
    fn save_as_offers_the_cc_name() {
        assert_eq!(save_as_name(None), "untitled.cc");
        assert_eq!(save_as_name(Some("job.camproj")), "job.cc");
        assert_eq!(save_as_name(Some("job.CAMPROJ")), "job.cc");
        assert_eq!(save_as_name(Some("job.cc")), "job.cc");
        assert_eq!(save_as_name(Some("job")), "job.cc");
        assert_eq!(save_as_name(Some(".camproj")), "untitled.cc");
        assert_eq!(save_as_name(Some("v1.2")), "v1.2.cc");
    }

    #[test]
    fn a_name_without_extension_gets_cc() {
        assert_eq!(with_default_extension(PathBuf::from("a/job")), PathBuf::from("a/job.cc"));
        assert_eq!(with_default_extension(PathBuf::from("a/job.camproj")), PathBuf::from("a/job.camproj"));
        assert_eq!(with_default_extension(PathBuf::from("a/job.cc")), PathBuf::from("a/job.cc"));
    }
}
