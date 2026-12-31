//! Linux-runnable pins of the destination spelling and comparison rules.
//! Provenance: CamCraft’s post-job review and the existing file writer.

use super::*;

fn windows_path(path: &str) -> Option<String> {
    windows_link_units(&path.encode_utf16().collect::<Vec<_>>())
        .map(|path| String::from_utf16(&path).unwrap())
}

#[test]
fn the_typed_windows_name_keeps_trailing_dots_and_spaces() {
    for name in [r"C:\output\O1234.", r"\\server\share\O1234 "] {
        let typed = Path::new(name);
        assert_eq!(write_spelling(typed, None), typed);
    }
    let link = Link {
        written: PathBuf::from(r"C:\shared\O1234"),
        resolved: Some(PathBuf::from(r"\\?\C:\SHARED\O1234")),
        parent: None,
    };
    assert_eq!(write_spelling(Path::new("selected.nc"), Some(link)), Path::new(r"C:\shared\O1234"));
}

#[test]
fn windows_link_payloads_use_drive_or_unc_spelling_for_writes() {
    assert_eq!(windows_path(r"\\?\C:\output\O1234."), Some(r"C:\output\O1234.".into()));
    assert_eq!(windows_path(r"\\?\UNC\server\share\O1234 "), Some(r"\\server\share\O1234 ".into()));
    assert_eq!(windows_path(r"relative\O1234."), Some(r"relative\O1234.".into()));
    assert_eq!(windows_path(r"\\?\Volume{abc}\O1234"), None);
}

#[test]
fn missing_canonical_identity_uses_the_available_directory_identity() {
    assert!(available_identity_agrees(Some(&1), None));
    assert!(available_identity_agrees(None, Some(&1)));
    assert!(available_identity_agrees::<u8>(None, None));
    assert!(!available_identity_agrees(Some(&1), Some(&2)));
}

#[test]
fn generated_names_accept_case_aliases_only_when_the_filesystem_resolved_them() {
    let save = |case_alias| SavedLink { target: Err(io::ErrorKind::NotFound), case_alias, dos_alias: false };
    let mut links = Links::from([(OsString::from("JOB_01.NC"), save(false))]);
    assert!(matching_link(&links, OsStr::new("job_01.nc")).is_none());
    links.get_mut(OsStr::new("JOB_01.NC")).unwrap().case_alias = true;
    assert!(matching_link(&links, OsStr::new("job_01.nc")).is_some());
    links.insert(OsString::from("job_01.nc"), save(false));
    assert!(!matching_link(&links, OsStr::new("job_01.nc")).unwrap().case_alias);
}

#[test]
fn generated_unicode_and_dos_aliases_require_native_lookup_evidence() {
    let name = OsStr::new("ÉBAUCHE.NC");
    let mut links = Links::from([(name.to_owned(), SavedLink {
        target: Err(io::ErrorKind::NotFound), case_alias: false, dos_alias: false,
    })]);
    assert!(matching_link(&links, OsStr::new("ébauche.nc")).is_none());
    assert!(matching_link(&links, OsStr::new("ÉBAUCHE.NC.")).is_none());

    links.get_mut(name).unwrap().case_alias = true;
    assert!(matching_link(&links, OsStr::new("ébauche.nc")).is_some());
    assert!(matching_link(&links, OsStr::new("ébauche.nc.")).is_none());

    links.get_mut(name).unwrap().dos_alias = true;
    assert!(matching_link(&links, OsStr::new("ÉBAUCHE.NC.")).is_some());
    assert!(matching_link(&links, OsStr::new("ébauche.nc.")).is_some());
}

#[cfg(unix)]
#[test]
fn a_post_job_destination_is_rechecked_when_placing_the_set() {
    use super::super::Inputs;
    use crate::posting::write::write_all_to;
    use std::fs;
    use std::os::unix::fs::symlink;

    let dir = tempfile::tempdir().expect("output folder");
    let old = dir.path().join("job_01_Face1.nc");
    let first = dir.path().join("job_02_Face2.nc");
    let second = dir.path().join("job_03_Face3.nc");
    fs::write(&old, "OLD PROGRAM").expect("previous program");
    let request = PostRequest::PerOp { dir: dir.path().to_path_buf(), program: "job".into() };
    let inputs = Inputs::capture(&crate::world::new_world(), &request);
    let paths = [old.as_path(), first.as_path(), second.as_path()];
    let targets = inputs.verify_outputs(&paths).expect("the job resolves the three outputs");
    let programs = paths.into_iter().zip(targets).map(|(path, target)| (path, "NEW PROGRAM", Ok(target)));

    // Pass the job's resolved targets to its writer. The placing seam
    // makes the last name alias the first new file after staging.
    let mut placed = 0;
    let why = write_all_to(programs, |new, target| {
        fs::rename(new, target)?;
        placed += 1;
        if placed == 2 {
            symlink(target, &second)?;
        }
        Ok(())
    })
    .expect_err("two names reached one file during placing");

    assert_eq!(placed, 2);
    assert!(why.contains("both names reach one file"), "{why}");
    assert!(why.contains("job_02_Face2.nc") && why.contains("job_03_Face3.nc"), "{why}");
    assert_eq!(fs::read_to_string(&old).expect("restored program"), "OLD PROGRAM");
    assert!(!first.exists(), "the first new file is removed");
    assert!(fs::symlink_metadata(&second).expect("injected link").is_symlink());
    assert_eq!(fs::read_dir(dir.path()).expect("output folder").count(), 2, "no temp files remain");
}
