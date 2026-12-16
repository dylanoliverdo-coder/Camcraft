//! A posted-program (NC) editor: the file a CAM system hands its editor, opened
//! byte-for-byte, checked with camcraft-gcode, saved as local drafts, and written
//! back only over the very bytes it opened.
//!
//! The rules (our own, from a programmer's walk of a posted file):
//! - A posted program is ASCII text. Its bytes are kept as they came, line ends
//!   included (LF, CRLF, or mixed): the editor never rewrites a line the
//!   programmer did not touch. Lines are counted at LF, as the parser counts them.
//! - Saving keeps a draft beside the posted file's identity, never over the post.
//! - Writing back to the posted file happens only when the file on disk is still
//!   the one opened; a newer post is never overwritten.

pub mod hub;

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Why a file could not be opened, saved or written back.
#[derive(Debug, PartialEq, Eq)]
pub enum EditError {
    /// The file could not be read or written: the OS message.
    Io(String),
    /// A byte outside printable ASCII, tab and line ends, at this 1-based line.
    NotText { line: usize },
    /// The file on disk is no longer the one opened (a newer post, or another edit).
    ChangedOnDisk,
    /// Not a posted program by its full path: a relative path, another
    /// extension, a link, an empty file or one over [`LIMIT`].
    NotAPost,
    /// Text that is empty or over [`LIMIT`] is never saved or written.
    EmptyOrTooLong,
}

/// The largest posted program the editor opens (16 MiB).
pub const LIMIT: u64 = 16 * 1024 * 1024;

/// The extensions a posted program carries.
pub const EXTENSIONS: [&str; 6] = ["nc", "tap", "mpf", "eia", "min", "cnc"];

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditError::Io(m) => write!(f, "{m}"),
            EditError::NotText { line } => write!(f, "line {line} holds a byte that is not plain NC text"),
            EditError::ChangedOnDisk => {
                write!(f, "the file changed on disk since it was opened; reopen the current post")
            }
            EditError::EmptyOrTooLong => write!(f, "the program is empty or over 16 MiB; nothing was written"),
            EditError::NotAPost => {
                write!(f, "choose a posted NC file (.nc .tap .mpf .eia .min .cnc) up to 16 MiB by its full path")
            }
        }
    }
}

fn io(e: std::io::Error) -> EditError {
    EditError::Io(e.to_string())
}

/// A posted program as opened: where it came from, its exact bytes, and the text
/// being edited (starts equal to the bytes).
#[derive(Debug, Clone)]
pub struct Posted {
    pub path: PathBuf,
    pub original: Vec<u8>,
    pub text: String,
}

/// The first byte that is not NC text, as a 1-based line; `None` when all are.
pub fn first_non_text(bytes: &[u8]) -> Option<usize> {
    let mut line = 1;
    for &b in bytes {
        match b {
            b'\n' => line += 1,
            b'\r' | b'\t' | 0x20..=0x7E => {}
            _ => return Some(line),
        }
    }
    None
}

impl Posted {
    /// Open a posted program: a full path to a plain file (no link) with an NC
    /// extension, up to [`LIMIT`] bytes, of plain ASCII NC text.
    pub fn open(path: &Path) -> Result<Posted, EditError> {
        let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
        if !path.is_absolute() || !EXTENSIONS.contains(&ext.as_str()) {
            return Err(EditError::NotAPost);
        }
        let meta = fs::symlink_metadata(path).map_err(io)?;
        if !meta.file_type().is_file() || meta.len() == 0 || meta.len() > LIMIT || !is_own_path(path) {
            return Err(EditError::NotAPost);
        }
        let original = read_post(path)?;
        Posted::from_bytes(path, original)
    }

    /// As [`Posted::open`], from bytes already read.
    pub fn from_bytes(path: &Path, original: Vec<u8>) -> Result<Posted, EditError> {
        if let Some(line) = first_non_text(&original) {
            return Err(EditError::NotText { line });
        }
        // Checked ASCII above, so this cannot fail.
        let text = String::from_utf8(original.clone()).map_err(|_| EditError::NotText { line: 1 })?;
        Ok(Posted { path: path.to_path_buf(), original, text })
    }

    /// Whether the text differs from the bytes that were opened.
    pub fn modified(&self) -> bool {
        self.text.as_bytes() != self.original.as_slice()
    }

    /// A short, stable name for the opened bytes (a folder name for its drafts, not
    /// a security check).
    pub fn key(&self) -> String {
        use sha2::{Digest, Sha256};
        let h = Sha256::digest(&self.original);
        let name = self.path.file_name().and_then(|n| n.to_str()).unwrap_or("program");
        let safe: String = name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' })
            .collect();
        let short: String = h.iter().take(8).map(|b| format!("{b:02x}")).collect();
        format!("{safe}-{short}")
    }

    /// Save the current text as a new draft under `drafts/<key>/`, never over the
    /// post. Returns the draft's path. A draft refuses non-text the same way.
    pub fn save_draft(&self, drafts: &Path) -> Result<PathBuf, EditError> {
        writable(self.text.as_bytes())?;
        // The same text as the newest draft keeps that draft.
        if let Some(last) = self.drafts(drafts).pop()
            && fs::read(&last).is_ok_and(|b| b == self.text.as_bytes())
        {
            return Ok(last);
        }
        let dir = drafts.join(self.key());
        fs::create_dir_all(&dir).map_err(io)?;
        let ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        let ext = self.path.extension().and_then(|e| e.to_str()).unwrap_or("nc");
        let mut n = 0;
        let mut target = dir.join(format!("{ms:015}-{n:03}.{ext}"));
        while target.exists() {
            n += 1;
            target = dir.join(format!("{ms:015}-{n:03}.{ext}"));
        }
        write_atomic(&target, self.text.as_bytes(), None)?;
        Ok(target)
    }

    /// The drafts kept for these opened bytes, oldest first.
    pub fn drafts(&self, drafts: &Path) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = fs::read_dir(drafts.join(self.key()))
            .map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.is_file()).collect())
            .unwrap_or_default();
        out.sort();
        out
    }

    /// Write the text back to the posted file, only while the file on disk is
    /// still byte-for-byte the one opened. After success the written text is the
    /// new "opened" state.
    pub fn write_back(&mut self) -> Result<(), EditError> {
        writable(self.text.as_bytes())?;
        if read_post(&self.path)? != self.original {
            return Err(EditError::ChangedOnDisk);
        }
        write_atomic(&self.path, self.text.as_bytes(), Some(&self.original))?;
        self.original = self.text.as_bytes().to_vec();
        Ok(())
    }
}

/// Read a post, never more than [`LIMIT`] bytes; empty or over-limit is not a post.
pub fn read_post(path: &Path) -> Result<Vec<u8>, EditError> {
    let mut data = Vec::new();
    fs::File::open(path).map_err(io)?.take(LIMIT + 1).read_to_end(&mut data).map_err(io)?;
    if data.is_empty() || data.len() as u64 > LIMIT {
        return Err(EditError::NotAPost);
    }
    Ok(data)
}

/// Text the editor may write: plain NC text, not empty, at most [`LIMIT`].
fn writable(bytes: &[u8]) -> Result<(), EditError> {
    if let Some(line) = first_non_text(bytes) {
        return Err(EditError::NotText { line });
    }
    if bytes.is_empty() || bytes.len() as u64 > LIMIT {
        return Err(EditError::EmptyOrTooLong);
    }
    Ok(())
}

/// The path is the file's own: no linked folder, `..` or other spelling between
/// it and the file (the resolved path is the same path, case aside on Windows).
fn is_own_path(path: &Path) -> bool {
    let Ok(real) = fs::canonicalize(path) else { return false };
    let real = real.to_string_lossy().into_owned();
    // Windows spells a resolved path \\?\C:\... and a share \\?\UNC\server\...
    let real = match real.strip_prefix(r"\\?\UNC\") {
        Some(share) => format!(r"\\{share}"),
        None => real.strip_prefix(r"\\?\").unwrap_or(&real).to_owned(),
    };
    let given = path.to_string_lossy();
    if cfg!(windows) {
        // Windows takes / and \ alike; only the folders named must be the same.
        real.eq_ignore_ascii_case(&given.replace('/', "\\"))
    } else {
        real == given
    }
}

/// Write through a fresh temporary file, then rename it over the target. With
/// `expect`, the target must still hold those bytes just before the rename.
fn write_atomic(target: &Path, bytes: &[u8], expect: Option<&[u8]>) -> Result<(), EditError> {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let tmp = target.with_extension(format!("nc-editor-{}-{nanos}.tmp", std::process::id()));
    let done = (|| {
        let mut f = fs::OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(io)?;
        f.write_all(bytes).map_err(io)?;
        f.sync_all().map_err(io)?;
        drop(f);
        if let Some(expect) = expect
            && read_post(target)? != expect
        {
            return Err(EditError::ChangedOnDisk);
        }
        fs::rename(&tmp, target).map_err(io)
    })();
    if done.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    done
}

/// What the parser reads in the text: shown under the editor, refreshed as the
/// programmer types.
#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub lines: usize,
    pub tools: Vec<u32>,
    pub sections: usize,
    /// The parser's first refusal: its 1-based line (0 = no line) and message.
    pub error: Option<(usize, String)>,
}

/// Read the program with camcraft-gcode (RS-274 / ISO 6983 milling).
pub fn summary(text: &str) -> Summary {
    let lines = if text.is_empty() { 0 } else { text.split_inclusive('\n').count() };
    match camcraft_gcode::parse(text) {
        Ok(p) => Summary { lines, tools: p.tools.clone(), sections: p.sections.len(), error: None },
        Err(e) => Summary { lines, tools: Vec::new(), sections: 0, error: Some((e.line(), e.to_string())) },
    }
}

/// Byte offset of the start of a 1-based line in `text` (end of text past the last).
pub fn line_start(text: &str, line: usize) -> usize {
    if line <= 1 {
        return 0;
    }
    let mut seen = 1;
    for (i, b) in text.bytes().enumerate() {
        if b == b'\n' {
            seen += 1;
            if seen == line {
                return i + 1;
            }
        }
    }
    text.len()
}

/// Where this program's drafts live: `<base>/JourneymanNC/drafts` style roots are
/// the caller's choice; this is the default under the user's local data folder.
pub fn default_drafts_root(app: &str) -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_DATA_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(std::env::temp_dir);
    base.join(app).join("drafts")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up program (no customer part): metric, one tool, one square.
    const SQUARE: &str = "%\r\nO1001 (SYNTHETIC SQUARE)\r\nG21 G90 G17\r\nT1 M6\r\nS8000 M3\r\nG0 X0 Y0 Z5.\r\nG1 Z-1. F300.\r\nG1 X10.\r\nG1 Y10.\r\nG1 X0\r\nG1 Y0\r\nG0 Z5.\r\nM30\r\n%\r\n";

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "nc-editor-test-{}-{}-{name}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        ));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn opening_keeps_every_byte_and_line_end() {
        let d = scratch("open");
        let f = d.join("square.nc");
        let mixed = "G21\nG0 X1\r\nG0 X2\rM30\r\n";
        fs::write(&f, mixed).unwrap();
        let p = Posted::open(&f).unwrap();
        assert_eq!(p.text, mixed);
        assert!(!p.modified());
    }

    #[test]
    fn a_byte_that_is_not_nc_text_is_refused_with_its_line() {
        let d = scratch("bin");
        let f = d.join("bad.nc");
        fs::write(&f, b"G21\nG0 X1\n\xff\n").unwrap();
        assert_eq!(Posted::open(&f).unwrap_err(), EditError::NotText { line: 3 });
    }

    #[test]
    fn a_draft_never_touches_the_post() {
        let d = scratch("draft");
        let f = d.join("square.nc");
        fs::write(&f, SQUARE).unwrap();
        let mut p = Posted::open(&f).unwrap();
        p.text.insert_str(line_start(&p.text, 2), "(CHECK THE VISE)\r\n");
        assert!(p.modified());
        let drafts = d.join("drafts");
        let saved = p.save_draft(&drafts).unwrap();
        assert_eq!(fs::read_to_string(&saved).unwrap(), p.text);
        assert_eq!(fs::read_to_string(&f).unwrap(), SQUARE, "the post is unchanged");
        assert_eq!(p.save_draft(&drafts).unwrap(), saved, "the same text keeps its draft");
        p.text.push_str("(SECOND)\r\n");
        let again = p.save_draft(&drafts).unwrap();
        assert_ne!(saved, again);
        assert_eq!(p.drafts(&drafts), {
            let mut v = vec![saved, again];
            v.sort();
            v
        });
    }

    #[test]
    fn writing_back_refuses_a_newer_post() {
        let d = scratch("newer");
        let f = d.join("square.nc");
        fs::write(&f, SQUARE).unwrap();
        let mut p = Posted::open(&f).unwrap();
        p.text.push_str("(EDIT)\r\n");
        fs::write(&f, "G21\nM30\n").unwrap(); // the CAM system posted again meanwhile
        assert_eq!(p.write_back().unwrap_err(), EditError::ChangedOnDisk);
        assert_eq!(fs::read_to_string(&f).unwrap(), "G21\nM30\n");
    }

    #[test]
    fn writing_back_over_the_same_post_keeps_the_edit() {
        let d = scratch("same");
        let f = d.join("square.nc");
        fs::write(&f, SQUARE).unwrap();
        let mut p = Posted::open(&f).unwrap();
        p.text = p.text.replace("F300.", "F250.");
        p.write_back().unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), p.text);
        assert!(!p.modified());
    }

    #[test]
    fn the_summary_reads_tools_and_names_a_bad_line() {
        let s = summary(SQUARE);
        assert_eq!(s.lines, 14);
        assert_eq!(s.error, None, "{s:?}");
        assert!(s.tools.contains(&1));
        let bad = summary("G21 G90\nG2 X10 Y0\nM30\n");
        let (line, _) = bad.error.expect("an arc with no centre is refused");
        assert_eq!(line, 2);
    }

    #[test]
    fn only_a_posted_file_by_its_full_path_opens() {
        let d = scratch("kinds");
        let txt = d.join("notes.txt");
        fs::write(&txt, "G21\n").unwrap();
        assert_eq!(Posted::open(&txt).unwrap_err(), EditError::NotAPost);
        let empty = d.join("empty.nc");
        fs::write(&empty, "").unwrap();
        assert_eq!(Posted::open(&empty).unwrap_err(), EditError::NotAPost);
        assert_eq!(Posted::open(Path::new("relative.nc")).unwrap_err(), EditError::NotAPost);
        let upper = d.join("PART.NC");
        fs::write(&upper, "G21\nM30\n").unwrap();
        assert!(Posted::open(&upper).is_ok(), "the extension is read without case");
    }

    #[test]
    fn empty_text_is_never_written() {
        let d = scratch("empty-write");
        let f = d.join("square.nc");
        fs::write(&f, SQUARE).unwrap();
        let mut p = Posted::open(&f).unwrap();
        p.text.clear();
        assert_eq!(p.write_back().unwrap_err(), EditError::EmptyOrTooLong);
        assert_eq!(p.save_draft(&d.join("drafts")).unwrap_err(), EditError::EmptyOrTooLong);
        assert_eq!(fs::read_to_string(&f).unwrap(), SQUARE);
        let left: Vec<_> = fs::read_dir(&d).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name()).collect();
        assert_eq!(left.len(), 1, "no temporary file is left: {left:?}");
    }

    #[test]
    fn a_post_on_a_share_opens_by_its_share_path() {
        // This PC's own admin share stands in for the shop's file server; skipped
        // where it does not answer.
        let d = scratch("share");
        let f = d.join("square.nc");
        fs::write(&f, SQUARE).unwrap();
        let local = f.to_string_lossy().into_owned();
        let Some((drive, rest)) = local.split_once(":\\") else { return };
        let share = PathBuf::from(format!(r"\\localhost\{drive}$\{rest}"));
        if !cfg!(windows) || !share.exists() {
            return;
        }
        let p = Posted::open(&share).expect("a post on a share opens");
        assert_eq!(p.text, SQUARE);
    }

    #[test]
    fn a_path_written_with_forward_slashes_opens() {
        let d = scratch("slashes");
        let f = d.join("square.nc");
        fs::write(&f, SQUARE).unwrap();
        let slashed = PathBuf::from(f.to_string_lossy().replace('\\', "/"));
        assert!(Posted::open(&slashed).is_ok(), "{}", slashed.display());
    }

    #[test]
    fn line_start_finds_lines_by_number() {
        let t = "a\nbb\r\nccc";
        assert_eq!(line_start(t, 1), 0);
        assert_eq!(line_start(t, 2), 2);
        assert_eq!(line_start(t, 3), 6);
        assert_eq!(line_start(t, 9), t.len());
    }
}
