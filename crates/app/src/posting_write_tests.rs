//! Tests of the NC file writers (#5852): a failed publication keeps the
//! previous output set byte for byte, and a good one writes every file.

use super::{next_number, write_all, write_all_with, write_one, write_one_with};
use std::path::{Path, PathBuf};

fn folder() -> tempfile::TempDir {
    tempfile::tempdir().expect("temp folder")
}

/// Every entry of `dir`, sorted, hidden temp files included.
fn listing(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("read folder")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).expect("read file")
}

/// A destination that no file can be renamed onto: a folder with a marker inside.
fn blocked(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::create_dir(&path).expect("blocking folder");
    std::fs::write(path.join("marker"), "keep").expect("marker");
    path
}

fn assert_blocked_untouched(path: &Path) {
    assert!(path.is_dir(), "{} is still a folder", path.display());
    assert_eq!(read(&path.join("marker")), "keep", "the folder's content is untouched");
}

fn set_read_only(path: &Path, on: bool) {
    let mut perms = std::fs::metadata(path).expect("meta").permissions();
    perms.set_readonly(on);
    std::fs::set_permissions(path, perms).expect("set read-only");
}

/// The writers share one process counter. A test that predicts the next
/// numbers stays valid only while no other test moves that counter (#6074).
fn hold_temp_counter() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|poison| poison.into_inner())
}

#[test]
fn two_replacements_succeed() {
    let _hold = hold_temp_counter();
    let tmp = folder();
    let dir = tmp.path();
    let (a, b) = (dir.join("job_1.nc"), dir.join("job_2.nc"));
    std::fs::write(&a, "OLD A").expect("old a");
    std::fs::write(&b, "OLD B").expect("old b");
    write_all(&[(&a, "NEW A"), (&b, "NEW B")]).expect("both written");
    assert_eq!((read(&a), read(&b)), ("NEW A".to_string(), "NEW B".to_string()));
    assert_eq!(listing(dir), ["job_1.nc", "job_2.nc"], "no temp or backup left");
}

#[test]
fn a_failure_at_the_second_destination_keeps_the_first_program() {
    let _hold = hold_temp_counter();
    let tmp = folder();
    let dir = tmp.path();
    let a = dir.join("job_1.nc");
    std::fs::write(&a, "OLD A\nG0 X0\n").expect("old a");
    let b = blocked(dir, "job_2.nc");
    let err = write_all(&[(&a, "NEW A"), (&b, "NEW B")]).expect_err("the second rename fails");
    assert!(err.contains("job_2.nc"), "the failing file is named: {err}");
    assert_eq!(read(&a), "OLD A\nG0 X0\n", "the first program keeps its original bytes");
    assert_blocked_untouched(&b);
    assert_eq!(listing(dir), ["job_1.nc", "job_2.nc"], "no temp or backup left");
}

#[test]
fn a_mixed_set_of_new_and_existing_files_rolls_back_exactly() {
    let _hold = hold_temp_counter();
    let tmp = folder();
    let dir = tmp.path();
    let (a, b) = (dir.join("job_1.nc"), dir.join("job_2.nc"));
    std::fs::write(&a, "OLD A").expect("old a");
    let c = blocked(dir, "job_3.nc");
    let err = write_all(&[(&a, "NEW A"), (&b, "NEW B"), (&c, "NEW C")]).expect_err("the third fails");
    assert!(err.contains("job_3.nc"), "named: {err}");
    assert_eq!(read(&a), "OLD A", "the existing file is restored");
    assert!(!b.exists(), "the new file is removed again");
    assert_blocked_untouched(&c);
    assert_eq!(listing(dir), ["job_1.nc", "job_3.nc"], "the previous set, nothing else");

    // The same mix without the blocker writes both.
    write_all(&[(&a, "NEW A"), (&b, "NEW B")]).expect("written");
    assert_eq!((read(&a), read(&b)), ("NEW A".to_string(), "NEW B".to_string()));
    assert_eq!(listing(dir), ["job_1.nc", "job_2.nc", "job_3.nc"]);
}

#[test]
fn a_failure_at_the_first_destination_touches_nothing() {
    let _hold = hold_temp_counter();
    let tmp = folder();
    let dir = tmp.path();
    let a = blocked(dir, "job_1.nc");
    let b = dir.join("job_2.nc");
    std::fs::write(&b, "OLD B").expect("old b");
    write_all(&[(&a, "NEW A"), (&b, "NEW B")]).expect_err("the first fails");
    assert_blocked_untouched(&a);
    assert_eq!(read(&b), "OLD B");
    assert_eq!(listing(dir), ["job_1.nc", "job_2.nc"]);
}

#[test]
fn a_failed_placement_over_an_existing_file_keeps_both_previous_files() {
    // Slot 2 has a previous file and its own placement fails: both
    // previous programs come back byte for byte, nothing else is left.
    let _hold = hold_temp_counter();
    let tmp = folder();
    let dir = tmp.path();
    let (a, b) = (dir.join("job_1.nc"), dir.join("job_2.nc"));
    std::fs::write(&a, "OLD A\n").expect("old a");
    std::fs::write(&b, "OLD B\n").expect("old b");
    let mut calls = 0;
    let err = write_all_with(&[(&a, "NEW A"), (&b, "NEW B")], |new, target| {
        calls += 1;
        if calls == 2 {
            return Err(std::io::Error::other("share dropped"));
        }
        std::fs::rename(new, target)
    })
    .expect_err("the second placement fails");
    assert!(err.contains("job_2.nc") && err.contains("share dropped"), "named: {err}");
    assert_eq!((read(&a), read(&b)), ("OLD A\n".to_string(), "OLD B\n".to_string()));
    assert_eq!(listing(dir), ["job_1.nc", "job_2.nc"], "no temp or backup left");
}

#[test]
fn a_read_only_destination_is_refused_by_both_writers() {
    let _hold = hold_temp_counter();
    let tmp = folder();
    let dir = tmp.path();
    let (a, b) = (dir.join("job_1.nc"), dir.join("job_2.nc"));
    std::fs::write(&a, "OLD A").expect("old a");
    std::fs::write(&b, "OLD B").expect("old b");
    set_read_only(&b, true);
    let err = write_all(&[(&a, "NEW A"), (&b, "NEW B")]).expect_err("read-only refuses");
    assert!(err.contains("job_2.nc") && err.contains("read-only"), "named: {err}");
    let err = write_one(&b, "NEW B").expect_err("read-only refuses");
    assert!(err.contains("job_2.nc") && err.contains("read-only"), "named: {err}");
    assert_eq!((read(&a), read(&b)), ("OLD A".to_string(), "OLD B".to_string()));
    assert!(std::fs::metadata(&b).expect("meta").permissions().readonly(), "still read-only");
    assert_eq!(listing(dir), ["job_1.nc", "job_2.nc"]);
    set_read_only(&b, false); // so the temp folder can be removed on every OS
}

#[test]
fn a_single_program_replaces_the_old_one() {
    let _hold = hold_temp_counter();
    let tmp = folder();
    let dir = tmp.path();
    let a = dir.join("job.nc");
    std::fs::write(&a, "OLD").expect("old");
    write_one(&a, "NEW").expect("written");
    assert_eq!(read(&a), "NEW");
    write_one(&dir.join("fresh.nc"), "FRESH").expect("a new file");
    assert_eq!(listing(dir), ["fresh.nc", "job.nc"], "no temp file left");
}

#[test]
fn a_failed_single_write_keeps_the_old_program() {
    let _hold = hold_temp_counter();
    let tmp = folder();
    let dir = tmp.path();
    let a = dir.join("job.nc");
    std::fs::write(&a, "OLD\nG0 X0\n").expect("old");
    let err = write_one_with(&a, "NEW", |_, _| Err(std::io::Error::other("disk full"))).expect_err("refused");
    assert!(err.contains("job.nc") && err.contains("disk full"), "named: {err}");
    assert_eq!(read(&a), "OLD\nG0 X0\n", "the old program keeps its bytes");
    assert_eq!(listing(dir), ["job.nc"], "the temp file is removed");

    // A folder at the destination refuses and stays as it was.
    let b = blocked(dir, "folder.nc");
    write_one(&b, "NEW").expect_err("a folder is no program");
    assert_blocked_untouched(&b);
    assert_eq!(listing(dir), ["folder.nc", "job.nc"]);
}

/// Foreign temp files under the next `count` names this process would
/// take beside `dir` (as another host with the same process number would).
fn foreign_temps(dir: &Path, kind: &str, count: usize) -> Vec<PathBuf> {
    let start = next_number() + 1;
    (start..start + count)
        .map(|n| {
            let path = dir.join(format!(".camcraft-{}-{n}.{kind}", std::process::id()));
            std::fs::write(&path, "FOREIGN").expect("foreign temp");
            path
        })
        .collect()
}

fn assert_foreign_kept(files: &[PathBuf]) {
    for path in files {
        assert_eq!(read(path), "FOREIGN", "{} is not ours: kept as it was", path.display());
    }
}

#[test]
fn a_temp_name_held_by_another_run_is_skipped_never_touched() {
    let _hold = hold_temp_counter();
    let tmp = folder();
    let dir = tmp.path();
    let (a, b) = (dir.join("job.nc"), dir.join("job_1.nc"));
    std::fs::write(&a, "OLD").expect("old");
    std::fs::write(&b, "OLD").expect("old");
    let news = foreign_temps(dir, "new", 4);
    write_one(&a, "NEW").expect("the next free name is used");
    let olds = foreign_temps(dir, "old", 4);
    let news2 = foreign_temps(dir, "new", 2);
    write_all(&[(&b, "NEW")]).expect("the next free names are used");
    assert_eq!((read(&a), read(&b)), ("NEW".to_string(), "NEW".to_string()));
    assert_foreign_kept(&news);
    assert_foreign_kept(&olds);
    assert_foreign_kept(&news2);
    assert_eq!(listing(dir).len(), 2 + 4 + 4 + 2, "only the foreign files beside the programs");
}

#[test]
fn no_free_temp_name_refuses_and_deletes_nothing() {
    let _hold = hold_temp_counter();
    let tmp = folder();
    let dir = tmp.path();
    let a = dir.join("job.nc");
    std::fs::write(&a, "OLD").expect("old");
    let news = foreign_temps(dir, "new", 64);
    write_one(&a, "NEW").expect_err("every name is held");
    write_all(&[(&a, "NEW")]).expect_err("every name is held");
    assert_eq!(read(&a), "OLD");
    assert_foreign_kept(&news);
    assert_eq!(listing(dir).len(), 1 + 64, "nothing removed, nothing left");
}

#[cfg(unix)]
mod unix {
    use super::{folder, listing, read};
    use crate::posting::write::{write_all, write_one};
    use std::os::unix::fs::{symlink, FileTypeExt, MetadataExt, PermissionsExt};
    use std::path::Path;

    fn mkfifo(path: &Path) {
        let made = std::process::Command::new("mkfifo").arg(path).status().expect("mkfifo runs");
        assert!(made.success(), "mkfifo {}", path.display());
    }

    #[test]
    fn a_fifo_destination_is_refused_by_name() {
        let _hold = super::hold_temp_counter();
        let tmp = folder();
        let dir = tmp.path();
        let fifo = dir.join("drip.nc");
        mkfifo(&fifo);
        let link = dir.join("via_link.nc");
        symlink(&fifo, &link).expect("link");
        for path in [&fifo, &link] {
            let err = write_one(path, "NEW").expect_err("a FIFO is no file");
            assert!(err.contains("not a regular file"), "named: {err}");
            let err = write_all(&[(path, "NEW")]).expect_err("a FIFO is no file");
            assert!(err.contains("not a regular file"), "named: {err}");
        }
        assert!(std::fs::metadata(&fifo).expect("meta").file_type().is_fifo(), "still a FIFO");
        assert_eq!(listing(dir), ["drip.nc", "via_link.nc"]);
    }

    #[test]
    fn a_file_this_user_may_not_write_is_refused() {
        // 0464: the owner may only read, the group may write.
        let _hold = super::hold_temp_counter();
        let tmp = folder();
        let dir = tmp.path();
        let (a, b) = (dir.join("job.nc"), dir.join("job_1.nc"));
        for path in [&a, &b] {
            std::fs::write(path, "OLD").expect("old");
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o464)).expect("mode");
        }
        let err = write_one(&a, "NEW").expect_err("no write permission");
        assert!(err.contains("job.nc"), "named: {err}");
        let err = write_all(&[(&b, "NEW")]).expect_err("no write permission");
        assert!(err.contains("job_1.nc"), "named: {err}");
        assert_eq!((read(&a), read(&b)), ("OLD".to_string(), "OLD".to_string()));
        assert_eq!(listing(dir), ["job.nc", "job_1.nc"]);
    }

    #[test]
    fn a_linked_destination_gets_the_program_at_its_target() {
        let _hold = super::hold_temp_counter();
        let tmp = folder();
        let (dir, share) = (tmp.path().join("out"), tmp.path().join("share"));
        std::fs::create_dir(&dir).expect("out");
        std::fs::create_dir(&share).expect("share");
        let (one, set) = (dir.join("prog.nc"), dir.join("job_1.nc"));
        std::fs::write(share.join("share_prog.nc"), "OLD").expect("old");
        std::fs::write(share.join("share_job.nc"), "OLD").expect("old");
        symlink(share.join("share_prog.nc"), &one).expect("link");
        symlink(share.join("share_job.nc"), &set).expect("link");
        write_one(&one, "NEW ONE").expect("written through the link");
        write_all(&[(&set, "NEW SET")]).expect("written through the link");
        assert_eq!(read(&share.join("share_prog.nc")), "NEW ONE");
        assert_eq!(read(&share.join("share_job.nc")), "NEW SET");
        for link in [&one, &set] {
            assert!(std::fs::symlink_metadata(link).expect("meta").file_type().is_symlink(), "still a link");
        }
        assert_eq!(listing(&share), ["share_job.nc", "share_prog.nc"], "no temp left at the target");

        // A dangling link is refused by name and left alone.
        let dangling = dir.join("gone.nc");
        symlink(share.join("missing.nc"), &dangling).expect("link");
        let err = write_one(&dangling, "NEW").expect_err("no target");
        assert!(err.contains("gone.nc") && err.contains("link"), "named: {err}");
        let err = write_all(&[(&dangling, "NEW")]).expect_err("no target");
        assert!(err.contains("gone.nc"), "named: {err}");
        assert!(!share.join("missing.nc").exists());
    }

    #[test]
    fn the_previous_file_mode_is_kept() {
        let _hold = super::hold_temp_counter();
        let tmp = folder();
        let dir = tmp.path();
        let (a, b) = (dir.join("job.nc"), dir.join("job_1.nc"));
        for path in [&a, &b] {
            std::fs::write(path, "OLD").expect("old");
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o640)).expect("mode");
        }
        write_one(&a, "NEW").expect("written");
        write_all(&[(&b, "NEW")]).expect("written");
        for path in [&a, &b] {
            let mode = std::fs::metadata(path).expect("meta").permissions().mode() & 0o777;
            assert_eq!(mode, 0o640, "{} keeps 0640", path.display());
        }
    }

    #[test]
    fn a_long_program_name_still_writes() {
        let _hold = super::hold_temp_counter();
        let tmp = folder();
        let path = tmp.path().join(format!("{}.nc", "p".repeat(240)));
        std::fs::write(&path, "OLD").expect("old");
        write_one(&path, "NEW").expect("the temp name stays short");
        assert_eq!(read(&path), "NEW");
    }

    #[test]
    fn a_hard_linked_destination_is_refused_by_name() {
        let tmp = folder();
        let dir = tmp.path();
        let prog = dir.join("prog.nc");
        let copy = dir.join("dnc_copy.nc");
        let other = dir.join("other.nc");
        std::fs::write(&prog, "OLD").expect("old");
        std::fs::hard_link(&prog, &copy).expect("hard link");
        std::fs::write(&other, "OLD OTHER").expect("other");
        let ino = std::fs::metadata(&prog).expect("meta").ino();

        let err = write_one(&prog, "NEW").expect_err("a hard-linked file must be refused");
        assert!(err.contains("prog.nc") && err.contains("hard links"), "named: {err}");
        let err = write_all(&[(&other, "NEW OTHER"), (&prog, "NEW")])
            .expect_err("a hard-linked file in a set must be refused");
        assert!(err.contains("prog.nc") && err.contains("hard links"), "named: {err}");

        assert_eq!((read(&prog), read(&copy), read(&other)), ("OLD".into(), "OLD".into(), "OLD OTHER".into()));
        let prog_meta = std::fs::metadata(&prog).expect("prog meta");
        let copy_meta = std::fs::metadata(&copy).expect("copy meta");
        assert_eq!((prog_meta.ino(), copy_meta.ino(), prog_meta.nlink()), (ino, ino, 2));
        assert_eq!(listing(dir), ["dnc_copy.nc", "other.nc", "prog.nc"], "no temp or backup left");
    }

    #[test]
    fn a_symlink_to_a_hard_linked_destination_is_refused_by_name() {
        let tmp = folder();
        let (out, share) = (tmp.path().join("out"), tmp.path().join("share"));
        std::fs::create_dir(&out).expect("out");
        std::fs::create_dir(&share).expect("share");
        let target = share.join("target.nc");
        let copy = share.join("dnc_copy.nc");
        let link = out.join("prog.nc");
        std::fs::write(&target, "OLD").expect("old");
        std::fs::hard_link(&target, &copy).expect("hard link");
        symlink(&target, &link).expect("symlink");

        for err in [
            write_one(&link, "NEW").expect_err("hard-linked symlink target must be refused"),
            write_all(&[(&link, "NEW")]).expect_err("hard-linked symlink target must be refused"),
        ] {
            assert!(err.contains("prog.nc") && err.contains("hard links"), "named: {err}");
        }
        assert_eq!((read(&target), read(&copy)), ("OLD".into(), "OLD".into()));
        assert_eq!(std::fs::metadata(&target).expect("meta").nlink(), 2);
        assert!(std::fs::symlink_metadata(&link).expect("meta").file_type().is_symlink());
        assert_eq!(listing(&share), ["dnc_copy.nc", "target.nc"], "no temp left at target");
    }
}
