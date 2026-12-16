//! A posted-program (NC) editor: the file a CAM system hands its editor, opened
//! byte-for-byte, checked with camcraft-gcode, saved as local drafts, and written
//! back only over the very bytes it opened.
//!
//! The rules (our own, from a programmer's walk of a posted file):
//! - A posted program is ASCII text. Line ends are kept as they came (LF, CRLF, CR
//!   or mixed): the editor never rewrites a line the programmer did not touch.
//! - Saving keeps a draft beside the posted file's identity, never over the post.
//! - Writing back to the posted file happens only when the file on disk is still
//!   the one opened; a newer post is never overwritten.

pub mod hub;

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::Write;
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
        if !meta.file_type().is_file() || meta.len() == 0 || meta.len() > LIMIT {
            return Err(EditError::NotAPost);
        }
        let original = fs::read(path).map_err(io)?;
        if original.is_empty() || original.len() as u64 > LIMIT {
            return Err(EditError::NotAPost);
        }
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
        let mut h = DefaultHasher::new();
        self.original.hash(&mut h);
        let name = self.path.file_name().and_then(|n| n.to_str()).unwrap_or("program");
        let safe: String = name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' })
            .collect();
        format!("{safe}-{:016x}", h.finish())
    }

    /// Save the current text as a new draft under `drafts/<key>/`, never over the
    /// post. Returns the draft's path. A draft refuses non-text the same way.
    pub fn save_draft(&self, drafts: &Path) -> Result<PathBuf, EditError> {
        if let Some(line) = first_non_text(self.text.as_bytes()) {
            return Err(EditError::NotText { line });
        }
        let dir = drafts.join(self.key());
        fs::create_dir_all(&dir).map_err(io)?;
        let ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        let ext = self.path.extension().and_then(|e| e.to_str()).unwrap_or("nc");
        let mut target = dir.join(format!("{ms}.{ext}"));
        let mut n = 1;
        while target.exists() {
            target = dir.join(format!("{ms}-{n}.{ext}"));
            n += 1;
        }
        write_atomic(&target, self.text.as_bytes())?;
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
        if let Some(line) = first_non_text(self.text.as_bytes()) {
            return Err(EditError::NotText { line });
        }
        let now = fs::read(&self.path).map_err(io)?;
        if now != self.original {
            return Err(EditError::ChangedOnDisk);
        }
        write_atomic(&self.path, self.text.as_bytes())?;
        self.original = self.text.as_bytes().to_vec();
        Ok(())
    }
}

fn write_atomic(target: &Path, bytes: &[u8]) -> Result<(), EditError> {
    let tmp = target.with_extension("nc-editor-tmp");
    {
        let mut f = fs::File::create(&tmp).map_err(io)?;
        f.write_all(bytes).map_err(io)?;
        f.sync_all().map_err(io)?;
    }
    fs::rename(&tmp, target).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        io(e)
    })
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
    fn line_start_finds_lines_by_number() {
        let t = "a\nbb\r\nccc";
        assert_eq!(line_start(t, 1), 0);
        assert_eq!(line_start(t, 2), 2);
        assert_eq!(line_start(t, 3), 6);
        assert_eq!(line_start(t, 9), t.len());
    }
}
