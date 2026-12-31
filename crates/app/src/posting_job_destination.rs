//! Output identities captured at Post and checked before any file is placed.
//! Provenance: CamCraft’s post-job review and the existing synchronous writer.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};

use super::PostRequest;

struct Directory {
    resolved: Option<PathBuf>,
    #[cfg(unix)]
    device_and_inode: (u64, u64),
    #[cfg(not(unix))]
    created: Option<std::time::SystemTime>,
}

impl Directory {
    fn read(path: &Path) -> io::Result<Self> {
        let meta = std::fs::metadata(path)?;
        if !meta.is_dir() {
            return Err(io::Error::from(io::ErrorKind::NotADirectory));
        }
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Ok(Self {
            resolved: path.canonicalize().ok(),
            #[cfg(unix)]
            device_and_inode: (meta.dev(), meta.ino()),
            #[cfg(not(unix))]
            created: meta.created().ok(),
        })
    }

    fn agrees(&self, current: &Self) -> bool {
        #[cfg(unix)]
        let metadata_agrees = self.device_and_inode == current.device_and_inode;
        #[cfg(not(unix))]
        let metadata_agrees = available_identity_agrees(self.created.as_ref(), current.created.as_ref());
        metadata_agrees && available_identity_agrees(self.resolved.as_ref(), current.resolved.as_ref())
    }
}

fn available_identity_agrees<T: Eq>(before: Option<&T>, current: Option<&T>) -> bool {
    before.zip(current).is_none_or(|(a, b)| a == b)
}

struct Link {
    written: PathBuf,
    resolved: Option<PathBuf>,
    parent: Option<Directory>,
}

type LinkStamp = Result<Link, io::ErrorKind>;

struct SavedLink {
    target: LinkStamp,
    /// Alternate spellings reached this entry at capture.
    case_alias: bool,
    dos_alias: bool,
}

type Links = BTreeMap<OsString, SavedLink>;

pub(super) struct Destination {
    folder: PathBuf,
    original: Directory,
    outputs: Outputs,
}

enum Outputs {
    Single { path: PathBuf, link: Option<LinkStamp> },
    Generated(Links),
}

impl Destination {
    pub(super) fn capture(request: &PostRequest, split: bool) -> Result<Self, String> {
        let target = request.target();
        let folder = match request {
            PostRequest::Program(_) => parent(target),
            PostRequest::PerOp { .. } => target,
        };
        let original = Directory::read(folder).map_err(|err| format!("cannot write {}: {err}", target.display()))?;
        let outputs = if !split && matches!(request, PostRequest::Program(_)) {
            Outputs::Single { link: saved_link(target), path: target.to_path_buf() }
        } else {
            Outputs::Generated(folder_links(folder).map_err(|err| format!("cannot read post destination {}: {err}", folder.display()))?)
        };
        Ok(Self { folder: folder.to_path_buf(), original, outputs })
    }

    pub(super) fn verify_folder(&self) -> Result<(), String> {
        if !Directory::read(&self.folder).is_ok_and(|current| self.original.agrees(&current)) {
            return Err(changed(&self.folder));
        }
        Ok(())
    }

    pub(super) fn verify(&self) -> Result<(), String> {
        self.verify_folder()?;
        // A native directory writer such as Agie has no shared file-write
        // hook. Verify its selected path here. Generated files are checked
        // by their actual names when the shared writer receives them.
        if let Outputs::Single { path, .. } = &self.outputs {
            let _ = self.verify_link(path)?;
        }
        Ok(())
    }

    pub(super) fn checked_target(&self, path: &Path) -> Result<PathBuf, String> {
        let target = self.verify_link(path)?.transpose()
            .map_err(|err| format!("cannot write {}: the link's target cannot be resolved: {err}", path.display()))?;
        // Unix keeps the resolved write path as before. Windows must use
        // ordinary DOS semantics for typed names (e.g. a trailing dot).
        #[cfg(not(windows))]
        {
            if let Some(resolved) = target.as_ref().and_then(|link| link.resolved.as_ref()) {
                return Ok(resolved.clone());
            }
            if target.is_none() && let (Some(folder), Some(name)) = (&self.original.resolved, path.file_name()) {
                return Ok(folder.join(name));
            }
        }
        Ok(write_spelling(path, target))
    }

    fn verify_link(&self, path: &Path) -> Result<Option<io::Result<Link>>, String> {
        let file_name = path.file_name().ok_or_else(|| format!("{}: no file name", path.display()))?;
        let before = match &self.outputs {
            Outputs::Single { link, .. } => link.as_ref(),
            Outputs::Generated(links) => matching_link(links, file_name).map(|link| &link.target),
        };
        let current = read_link_target(path);
        if !link_agrees(before, current.as_ref()) {
            return Err(changed(path));
        }
        Ok(current)
    }
}

fn write_spelling(typed: &Path, link: Option<Link>) -> PathBuf {
    link.map_or_else(|| typed.to_path_buf(), |link| link.written)
}

fn parent(path: &Path) -> &Path {
    path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."))
}

fn changed(path: &Path) -> String {
    format!("post destination {} changed while the post was checking it; press Post again", path.display())
}

fn link_agrees(before: Option<&LinkStamp>, current: Option<&io::Result<Link>>) -> bool {
    match (before, current) {
        (None, None) => true,
        (Some(Ok(before)), Some(Ok(current))) => match (&before.resolved, &current.resolved) {
            (Some(before), Some(current)) => before == current,
            _ => before.written == current.written
                && before.parent.as_ref().zip(current.parent.as_ref()).is_none_or(|(a, b)| a.agrees(b)),
        },
        (Some(Err(before)), Some(Err(current))) => *before == current.kind(),
        _ => false,
    }
}

fn saved_link(path: &Path) -> Option<LinkStamp> {
    read_link_target(path).map(|link| link.map_err(|err| err.kind()))
}

fn read_link_target(path: &Path) -> Option<io::Result<Link>> {
    match path.symlink_metadata() {
        Ok(meta) if meta.file_type().is_symlink() => Some(resolve_link(path)),
        _ => None,
    }
}

fn resolve_link(path: &Path) -> io::Result<Link> {
    // Follow final-component links for a write target without inheriting the
    // spelling or Win32 namespace that canonicalize uses for comparison.
    let mut written = path.to_path_buf();
    for _ in 0..40 {
        if !written.symlink_metadata()?.file_type().is_symlink() {
            let resolved = written.canonicalize().ok();
            #[cfg(windows)]
            if !available_identity_agrees(path.canonicalize().ok().as_ref(), resolved.as_ref()) {
                return Err(io::Error::other("the link has no equivalent ordinary write path"));
            }
            let parent = Directory::read(parent(&written)).ok();
            return Ok(Link { written, resolved, parent });
        }
        let target = std::fs::read_link(&written)?;
        #[cfg(windows)]
        let target = link_spelling(target)?;
        written = parent(&written).join(target);
    }
    Err(io::Error::other("too many destination links"))
}

#[cfg(windows)]
fn link_spelling(path: PathBuf) -> io::Result<PathBuf> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    let units: Vec<_> = path.as_os_str().encode_wide().collect();
    let plain = windows_link_units(&units).ok_or_else(|| io::Error::other("the link has no drive or UNC write path"))?;
    Ok(PathBuf::from(OsString::from_wide(&plain)))
}

/// Convert a DOS/UNC spelling returned by read_link. The typed output
/// itself never goes through this function, including trailing dots/spaces.
#[cfg(any(windows, test))]
fn windows_link_units(path: &[u16]) -> Option<Vec<u16>> {
    let starts = |prefix: &[u8]| {
        path.get(..prefix.len()).is_some_and(|head| head.iter().zip(prefix)
            .all(|(&unit, byte)| u8::try_from(unit).is_ok_and(|unit| unit.eq_ignore_ascii_case(byte))))
    };
    if starts(br"\\?\UNC\") {
        return Some([u16::from(b'\\'), u16::from(b'\\')].into_iter().chain(path[8..].iter().copied()).collect());
    }
    if starts(br"\\?\") {
        let drive = path.get(4..7)?;
        return (u8::try_from(drive[0]).is_ok_and(|unit| unit.is_ascii_alphabetic())
            && drive[1] == u16::from(b':') && drive[2] == u16::from(b'\\')).then(|| path[4..].to_vec());
    }
    Some(path.to_vec())
}

fn change_case(name: &OsStr, upper: bool) -> OsString {
    match (name.to_str(), upper) {
        (Some(text), true) => text.to_uppercase().into(),
        (Some(text), false) => text.to_lowercase().into(),
        (None, true) => name.to_ascii_uppercase(),
        (None, false) => name.to_ascii_lowercase(),
    }
}

fn matching_link<'a>(links: &'a Links, name: &OsStr) -> Option<&'a SavedLink> {
    links.get(name).or_else(|| {
        let mut matches = links.iter().filter(|(spelling, link)| {
            let name = if link.dos_alias {
                name.to_str().map_or(name, |text| OsStr::new(text.trim_end_matches(['.', ' '])))
            } else {
                name
            };
            spelling.as_os_str() == name
                || link.case_alias && change_case(spelling, false) == change_case(name, false)
        });
        let (_, found) = matches.next()?;
        matches.next().is_none().then_some(found)
    })
}

fn folder_links(folder: &Path) -> io::Result<Links> {
    let mut links = Links::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_symlink() && let Some(target) = saved_link(&entry.path()) {
            links.insert(entry.file_name(), SavedLink { target, case_alias: false, dos_alias: false });
        }
    }

    let aliases: Vec<_> = links.keys().map(|name| {
        let payload = std::fs::read_link(folder.join(name)).ok();
        let same_link = |alternate: &OsStr| {
            alternate != name && !links.contains_key(alternate)
                && payload.as_ref().is_some_and(|target| std::fs::read_link(folder.join(alternate)).as_ref().is_ok_and(|found| found == target))
        };
        let case_alias = [false, true].into_iter().any(|upper| same_link(&change_case(name, upper)));
        let dos_alias = cfg!(windows) && {
            let mut dotted = name.clone();
            dotted.push(".");
            same_link(&dotted)
        };
        (name.clone(), case_alias, dos_alias)
    }).collect();
    for (name, case_alias, dos_alias) in aliases {
        if let Some(link) = links.get_mut(&name) {
            link.case_alias = case_alias;
            link.dos_alias = dos_alias;
        }
    }
    Ok(links)
}

#[cfg(test)]
#[path = "posting_job_destination_tests.rs"]
mod tests;
