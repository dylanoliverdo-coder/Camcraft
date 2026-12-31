//! Publication of posted NC files (#5852): one program, or a whole set
//! of programs, replaces the previous output only when every write
//! succeeds. A failure returns an error and leaves the previous files
//! byte for byte; a half-written program never stands at a destination.
//!
//! Provenance: our own design (issue #5852). The same-folder temp file
//! renamed over its target is the general atomic-replace technique of
//! POSIX `rename(2)` and Win32 `MoveFileEx`, as the project save uses.

use std::fs::Permissions;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// A fresh number for temp names in this process.
fn next_number() -> usize {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// The folder a file lives in (`.` for a bare file name).
fn folder_of(path: &Path) -> &Path {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    }
}

/// How many temp names a writer tries before it refuses.
const TEMP_TRIES: usize = 16;

/// A hidden temp name beside `target`. It is short and does not carry
/// the target's name, so a long program name never makes it too long.
fn temp_beside(target: &Path, kind: &str) -> PathBuf {
    folder_of(target).join(format!(".camcraft-{}-{}.{kind}", std::process::id(), next_number()))
}

/// A new file beside `target` under a temp name that nobody holds,
/// filled by `fill`. A name that exists already (another run, another
/// host with the same process number) is skipped, never touched; a
/// failed fill removes only the file this call created.
fn create_beside(
    target: &Path,
    kind: &str,
    mut fill: impl FnMut(&mut std::fs::File) -> io::Result<()>,
) -> io::Result<PathBuf> {
    for _ in 0..TEMP_TRIES {
        let path = temp_beside(target, kind);
        let mut file = match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        return match fill(&mut file) {
            Ok(()) => Ok(path),
            Err(e) => {
                drop(file);
                let _ = std::fs::remove_file(&path); // ours: created above
                Err(e)
            }
        };
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("no free temp name beside {}", target.display())))
}

/// The file a destination names: itself, or the file its symbolic link
/// points to (a link into a machine share keeps getting the program). A
/// link whose target cannot be resolved is refused by name.
fn resolve(path: &Path) -> Result<PathBuf, String> {
    if let Some(target) = super::job::window_target(path) {
        return target;
    }
    path.file_name().ok_or_else(|| format!("{}: no file name", path.display()))?;
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => std::fs::canonicalize(path)
            .map_err(|e| format!("cannot write {}: the link's target cannot be resolved: {e}", path.display())),
        _ => Ok(path.to_path_buf()),
    }
}

/// The permissions of the previous file at `target`, `None` when there
/// is none (a folder there makes the final rename fail). Refused by
/// name: a destination that is not a regular file (a FIFO or a device
/// would silently become a plain file), a read-only file, a file with
/// more than one hard link on Unix (a rename would detach its other
/// names; see #5900 and `docs/decisions/5900-refuse-hard-linked-nc-destination.md`
/// for the Windows limit), and a file this user may not write - posting
/// never overrides that protection.
fn previous(path: &Path, target: &Path) -> Result<Option<Permissions>, String> {
    let meta = match std::fs::metadata(target) {
        Ok(meta) if meta.is_dir() => return Ok(None),
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("cannot write {}: {e}", path.display())),
    };
    if !meta.is_file() {
        return Err(format!("cannot write {}: not a regular file", path.display()));
    }
    if meta.permissions().readonly() {
        return Err(format!("cannot write {}: the file is read-only", path.display()));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.nlink() > 1 {
            return Err(format!(
                "cannot write {}: the file has {} hard links; replacing it would detach the other names",
                path.display(),
                meta.nlink()
            ));
        }
    }
    // Proof of write permission without changing a byte (no truncate).
    std::fs::OpenOptions::new()
        .write(true)
        .open(target)
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(Some(meta.permissions()))
}

/// Stage `text` beside `target`, flushed, with the previous file's permissions.
fn stage(target: &Path, text: &str, perms: Option<&Permissions>) -> io::Result<PathBuf> {
    let new = create_beside(target, "new", |f| {
        f.write_all(text.as_bytes())?;
        f.sync_all()
    })?;
    if let Some(perms) = perms {
        // Best effort: a share that refuses a mode change still gets the program.
        let _ = std::fs::set_permissions(&new, perms.clone());
    }
    Ok(new)
}

/// Write one program to `path` atomically: a temp file beside its
/// target, then renamed over it. On any failure the temp file is
/// removed and the previous file stays as it was.
pub(super) fn write_one(path: &Path, text: &str) -> Result<(), String> {
    write_one_with(path, text, |tmp, target| std::fs::rename(tmp, target))
}

/// [`write_one`] with the final step given, so a test can make it fail.
fn write_one_with(
    path: &Path,
    text: &str,
    publish: impl FnOnce(&Path, &Path) -> io::Result<()>,
) -> Result<(), String> {
    write_one_to(path, text, &resolve(path)?, publish)
}

/// Use the validated target of a background post without following its
/// selected link a second time.
pub(super) fn write_one_to(
    path: &Path,
    text: &str,
    target: &Path,
    publish: impl FnOnce(&Path, &Path) -> io::Result<()>,
) -> Result<(), String> {
    let perms = previous(path, target)?;
    let tmp = stage(target, text, perms.as_ref()).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    publish(&tmp, target).map_err(|e| {
        let _ = std::fs::remove_file(&tmp); // ours: staged above
        format!("cannot write {}: {e}", path.display())
    })
}

/// One destination of a set while it is published.
struct Slot<'a> {
    path: &'a Path,
    /// The file written: `path`, or the target of its link.
    target: PathBuf,
    /// The staged new program beside `target`.
    new: PathBuf,
    /// The previous file is there (its permissions).
    perms: Option<Permissions>,
    /// A second name of the previous file, kept until the set is in place.
    backup: Option<PathBuf>,
    /// The new program stands at `target`.
    placed: bool,
}

/// A second name for the previous file beside `target`: a hard link,
/// or a copy where the file system has none. The destination itself
/// is never moved, so it holds a whole program at every moment.
/// A name that exists already is skipped; nothing is ever copied over it.
fn keep_previous(target: &Path, perms: &Permissions) -> io::Result<PathBuf> {
    for _ in 0..TEMP_TRIES {
        let backup = temp_beside(target, "old");
        match std::fs::hard_link(target, &backup) {
            Ok(()) => return Ok(backup),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(_) => break, // no hard links here: copy
        }
    }
    let backup = create_beside(target, "old", |f| {
        io::copy(&mut std::fs::File::open(target)?, f)?;
        f.sync_all()
    })?;
    let _ = std::fs::set_permissions(&backup, perms.clone());
    Ok(backup)
}

/// Write every file or none: each new program staged beside its target,
/// then each previous file given a second name and the new one renamed
/// over the target. A failure puts every previous file back, removes
/// the new ones and returns the error, so the previous set stands.
pub(super) fn write_all(files: &[(&Path, &str)]) -> Result<(), String> {
    write_all_with(files, |new, target| std::fs::rename(new, target))
}

/// [`write_all`] with the placing rename given, so a test can make it fail.
fn write_all_with(
    files: &[(&Path, &str)],
    place: impl FnMut(&Path, &Path) -> io::Result<()>,
) -> Result<(), String> {
    write_all_to(files.iter().map(|&(path, text)| (path, text, resolve(path))), place)
}

/// Stage and replace a set using the targets the caller resolved.
pub(super) fn write_all_to<'a>(
    files: impl ExactSizeIterator<Item = (&'a Path, &'a str, Result<PathBuf, String>)>,
    mut place: impl FnMut(&Path, &Path) -> io::Result<()>,
) -> Result<(), String> {
    let (names, targets) = files
        .map(|(path, text, target)| Ok(((path, text), target?)))
        .collect::<Result<(Vec<_>, Vec<_>), String>>()?;
    // #7417: every writer of a set passes here, the window and the post job.
    refuse_shared(&names, &targets)?;
    let mut slots: Vec<Slot> = Vec::with_capacity(names.len());
    for ((path, text), target) in names.into_iter().zip(targets) {
        let staged = (|| {
            let perms = previous(path, &target)?;
            let new = stage(&target, text, perms.as_ref()).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
            slots.push(Slot { path, target, new, perms, backup: None, placed: false });
            Ok::<(), String>(())
        })();
        if let Err(err) = staged {
            return Err(roll_back(&slots, err));
        }
    }
    for i in 0..slots.len() {
        let slot = &mut slots[i];
        if let Some(perms) = &slot.perms {
            match keep_previous(&slot.target, perms) {
                Ok(backup) => slot.backup = Some(backup),
                Err(e) => {
                    let err = format!("cannot keep the previous {}: {e}", slot.path.display());
                    return Err(roll_back(&slots, err));
                }
            }
        }
        if slot.perms.is_none() {
            // No file was there at staging. A file there now that is an
            // earlier slot's new program means two spellings of one new
            // file (a file system without case): refuse, put the set back.
            let (earlier, rest) = slots.split_at(i);
            let slot = &rest[0];
            if let Some(first) = earlier.iter().find(|e| e.placed && same_file(&e.target, &slot.target)) {
                let err = shared_refusal(first.path, slot.path, &slot.target);
                return Err(roll_back(&slots, err));
            }
        }
        let slot = &mut slots[i];
        if let Err(e) = place(&slot.new, &slot.target) {
            let err = format!("cannot write {}: {e}", slot.path.display());
            return Err(roll_back(&slots, err));
        }
        slot.placed = true;
    }
    // Every file is in place: a second name left behind is untidy, not
    // a wrong program - never a refusal after the write.
    for backup in slots.iter().filter_map(|s| s.backup.as_ref()) {
        let _ = std::fs::remove_file(backup);
    }
    Ok(())
}

/// What makes two destinations one file (#7417).
#[derive(PartialEq)]
enum FileKey {
    /// An existing file: its device and file number (Unix), or its
    /// canonical path, which carries the stored spelling (elsewhere).
    #[cfg(unix)]
    Id(u64, u64),
    /// A file that is not there yet: its folder's canonical path and its name.
    Path(PathBuf),
}

/// The key of `target`; `None` when neither it nor its folder resolves
/// (staging then refuses it by name).
fn file_key(target: &Path) -> Option<FileKey> {
    if let Ok(meta) = std::fs::metadata(target) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            return Some(FileKey::Id(meta.dev(), meta.ino()));
        }
        #[cfg(not(unix))]
        {
            let _ = meta;
            return std::fs::canonicalize(target).ok().map(FileKey::Path);
        }
    }
    let name = target.file_name()?;
    std::fs::canonicalize(folder_of(target)).ok().map(|folder| FileKey::Path(folder.join(name)))
}

/// Both paths name one existing file.
fn same_file(a: &Path, b: &Path) -> bool {
    std::fs::metadata(a).is_ok() && std::fs::metadata(b).is_ok() && matches!((file_key(a), file_key(b)), (Some(x), Some(y)) if x == y)
}

fn shared_refusal(first: &Path, second: &Path, target: &Path) -> String {
    format!(
        "cannot write {} and {}: both names reach one file ({}), so one program would replace the other",
        first.display(),
        second.display(),
        target.display()
    )
}

/// Refuse a set in which two destinations reach one file (links, two
/// spellings of one path), before any file is written (#7417).
fn refuse_shared(files: &[(&Path, &str)], targets: &[PathBuf]) -> Result<(), String> {
    let keys: Vec<Option<FileKey>> = targets.iter().map(|t| file_key(t)).collect();
    for (j, key) in keys.iter().enumerate() {
        let Some(key) = key else { continue };
        if let Some(i) = keys[..j].iter().position(|k| k.as_ref() == Some(key)) {
            return Err(shared_refusal(files[i].0, files[j].0, &targets[j]));
        }
    }
    Ok(())
}

/// Put the previous set back, last slot first, remove every staged
/// file, and return `err` - with every restore that failed named, and
/// its second name kept so that no previous file is lost.
fn roll_back(slots: &[Slot], err: String) -> String {
    let mut failed = Vec::new();
    for slot in slots.iter().rev() {
        let undone = match (&slot.backup, slot.placed) {
            (Some(backup), true) => std::fs::rename(backup, &slot.target).map_err(|e| {
                format!("{}: {e}; the previous file is kept at {}", slot.path.display(), backup.display())
            }),
            (Some(backup), false) => {
                let _ = std::fs::remove_file(backup); // the target was never replaced
                Ok(())
            }
            (None, true) => std::fs::remove_file(&slot.target).map_err(|e| format!("{}: {e}", slot.path.display())),
            (None, false) => Ok(()),
        };
        if let Err(why) = undone {
            failed.push(why);
        }
        if !slot.placed {
            let _ = std::fs::remove_file(&slot.new);
        }
    }
    if failed.is_empty() {
        return err;
    }
    format!("{err}; the previous files were not all restored: {}", failed.join("; "))
}

#[cfg(test)]
#[path = "posting_write_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "posting_write_shared_tests.rs"]
mod shared_tests;

#[cfg(all(test, unix))]
#[path = "posting_write_disk_full_tests.rs"]
mod disk_full_tests;
