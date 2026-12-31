//! Flow v2 slice 35: "My tools", the user's own tool library: one
//! `camcraft-tools` file (`tool_library`, the format that Export writes) in
//! the user data folder. A tool goes in with all that its document states of
//! it: its cutting data, its holder or body, its drawn cutter and its
//! component stack. The file states no tool number of a job. An edit is
//! planned in an empty world through the same export and import that a user
//! runs, so the format has one writer and one reader, and it is written
//! whole or not at all: what goes in comes back the same, or the save is
//! refused and the file stays (`parts`: the component ids of two documents).
//! Nothing here touches a document or its history; `landing` says what "Add
//! to document" gives the import.
//! Provenance: our own store over our own format, the folder order of the
//! user machines folder (`machine::store`); no HSMWorks material involved.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use flecs_ecs::prelude::World;

use crate::commands::{History, ImportTools};
use crate::data_dir::{MAX_LIBRARY_BYTES, check_written_size, read_bounded_text};
use crate::machine::store::write_atomic;
use crate::tool_library::{EXTENSION, LibraryTool, export_tool, export_tool_library, parse_tool_library};
use crate::tools::Tool;

mod landing;
mod parts;
pub use landing::{for_document, is_in};

/// The override: an absolute folder for the user's tool library.
pub const ENV_VAR: &str = "CAMCRAFT_TOOLS";

/// The user tools folder from an environment lookup, for the named platform.
/// `None`: no home to put one in.
#[must_use]
pub fn user_dir_for(os: &str, get: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let abs = |k: &str| get(k).map(PathBuf::from).filter(|p| p.is_absolute());
    if let Some(dir) = abs(ENV_VAR) {
        return Some(dir);
    }
    let data = match os {
        "windows" => abs("APPDATA"),
        "macos" => abs("HOME").map(|h| h.join("Library").join("Application Support")),
        _ => abs("XDG_DATA_HOME").or_else(|| abs("HOME").map(|h| h.join(".local").join("share"))),
    }?;
    Some(data.join("camcraft").join("tools"))
}

/// The user tools folder for this process.
#[must_use]
pub fn user_dir() -> Option<PathBuf> {
    user_dir_for(std::env::consts::OS, |k| std::env::var_os(k))
}

/// The library file in `dir`.
#[must_use]
pub fn library_path(dir: &Path) -> PathBuf {
    dir.join(format!("my-tools.{EXTENSION}"))
}

/// The tools of the file. A file that does not exist yet holds none; a file
/// that does not read is refused by name, and never written over.
pub fn load(path: &Path) -> Result<Vec<LibraryTool>, String> {
    load_within(path, MAX_LIBRARY_BYTES)
}

fn load_within(path: &Path, max_bytes: u64) -> Result<Vec<LibraryTool>, String> {
    match read_bounded_text(path, max_bytes) {
        Ok(text) => parse_tool_library(&text).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e.to_string()),
    }
}

/// Write `tools` as the whole file. A library with no tool has no file.
fn save(path: &Path, tools: &[LibraryTool]) -> Result<(), String> {
    save_within(path, tools, MAX_LIBRARY_BYTES)
}

fn save_within(path: &Path, tools: &[LibraryTool], max_bytes: u64) -> Result<(), String> {
    if tools.is_empty() {
        return match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", path.display())),
            _ => Ok(()),
        };
    }
    let mut table = Vec::new();
    let mut landing = Vec::with_capacity(tools.len());
    for t in tools {
        // A number belongs to a job: the empty world gives each tool a free one,
        // and no number of a job reaches the file's reader as a wish.
        let mut t = LibraryTool { number: None, ..t.clone() };
        if let Some(a) = &t.assembly {
            t.assembly = Some(parts::fit(a, &mut table)?.0);
        }
        landing.push(t);
    }
    let scratch = crate::world::new_world();
    let import = ImportTools::new(&scratch, landing).map_err(|e| e.to_string())?;
    History::default().execute(&scratch, import);
    let text = export_tool_library(&scratch)?;
    // What the file will give back is checked before it takes the old one's
    // place: the new tool, and each tool that was there.
    kept(tools, &parse_tool_library(&text)?)?;
    check_written_size(path, text.len(), max_bytes).map_err(|e| e.to_string())?;
    write_atomic(path, &text).map_err(|e| e.to_string())
}

/// Refuse by name when `back`, read from the text to write, is not `tools`.
fn kept(tools: &[LibraryTool], back: &[LibraryTool]) -> Result<(), String> {
    for t in tools {
        let same = back.iter().find(|b| b.name == t.name).map_or(Ok(false), |b| parts::same(t, b))?;
        if !same {
            return Err(format!("My tools would not give '{}' back as it is now; nothing is written", t.name));
        }
    }
    if back.len() != tools.len() {
        return Err(format!("My tools would hold {} tools in place of {}; nothing is written", back.len(), tools.len()));
    }
    Ok(())
}

/// The document's tool `name` as the file would hold it. The other tools of
/// the document are not read: one that the reader refuses stops nothing here.
fn of_document(world: &World, name: &str) -> Result<LibraryTool, String> {
    parse_tool_library(&export_tool(world, name)?)?.pop().ok_or_else(|| format!("the document has no tool '{name}'"))
}

/// `name`, or the first "name (2)", "name (3)"... that `tools` does not hold.
pub fn free_name(tools: &[LibraryTool], name: &str) -> Result<String, String> {
    let taken = |n: &str| tools.iter().any(|t| t.name == n);
    if !taken(name) {
        return Ok(name.to_owned());
    }
    // A name twice would make the whole file unreadable.
    (2..10_000).map(|k| format!("{name} ({k})")).find(|n| !taken(n)).ok_or_else(|| format!("My tools has no free name for another '{name}'"))
}

/// Put a copy of the document's tool `name` into the file. A name that the
/// file holds gets a number, so no tool is ever replaced. Returns the name
/// that the copy has.
pub fn add_from(world: &World, name: &str, path: &Path) -> Result<String, String> {
    add(of_document(world, name)?, path)
}

/// Put a bare tool (a shipped one) into the file, as [`add_from`] does.
pub fn add_tool(name: &str, tool: Tool, path: &Path) -> Result<String, String> {
    add(LibraryTool::bare(name, tool), path)
}

/// Put `tool` into the file under a free name, as [`add_from`] does.
pub fn add(mut tool: LibraryTool, path: &Path) -> Result<String, String> {
    let mut tools = load(path)?;
    tool.name = free_name(&tools, &tool.name)?;
    let name = tool.name.clone();
    tools.push(tool);
    save(path, &tools)?;
    Ok(name)
}

/// Take the tool `name` out of the file.
pub fn remove(path: &Path, name: &str) -> Result<(), String> {
    let mut tools = load(path)?;
    let before = tools.len();
    tools.retain(|t| t.name != name);
    if tools.len() == before {
        return Err(format!("My tools holds no tool '{name}'"));
    }
    save(path, &tools)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, SetToolBody};
    use crate::{model, tool_body};

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("camcraft_my_tools_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn shipped(name: &str) -> Tool {
        crate::tools::catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("shipped")
    }

    /// A tool goes in with its holder and comes out the same; a taken name
    /// gets a number; the document does not change.
    #[test]
    fn a_tool_of_the_document_goes_in_whole_and_never_replaces_one() {
        let path = library_path(&dir("whole"));
        let (w, mut h) = (crate::world::new_world(), History::default());
        h.execute(&w, AddTool::new(&w, "Shop", shipped("EM-0600-4FL")).expect("tool"));
        h.execute(&w, SetToolBody::library(&w, "Shop", "BT30 ER20", None, None).expect("holder"));
        let before = export_tool_library(&w).expect("export");
        assert!(load(&path).expect("no file yet").is_empty());
        assert_eq!(add_from(&w, "Shop", &path).as_deref(), Ok("Shop"));
        assert_eq!(add_from(&w, "Shop", &path).as_deref(), Ok("Shop (2)"));
        let tools = load(&path).expect("reads");
        let e = model::find_by_name(&w, "Shop").expect("tool");
        for t in &tools {
            assert_eq!(Some(&t.tool), model::tool_of(&w, &e).as_ref(), "{}: the same definition", t.name);
            let holder = |b: &crate::schema::ToolBody| b.library.as_ref().map(|r| (r.entry.clone(), r.projection));
            assert_eq!(t.body.as_ref().and_then(holder), tool_body::body_of(&w, &e).as_ref().and_then(holder), "{}: the same holder", t.name);
        }
        assert_eq!(tools.len(), 2);
        assert_eq!(export_tool_library(&w).expect("export"), before, "the document does not change");
        assert!(add_from(&w, "Gone", &path).is_err_and(|why| why.contains("Gone")));
        let _ = std::fs::remove_dir_all(dir("whole"));
    }

    /// Remove takes one tool out; the last one takes the file away; a file
    /// that does not read is refused and stays as it is.
    #[test]
    fn remove_keeps_the_others_and_a_broken_file_is_never_written_over() {
        let folder = dir("remove");
        let path = library_path(&folder);
        for n in ["EM-0600-4FL", "BN-0600"] {
            add_tool(n, shipped(n), &path).expect("added");
        }
        assert!(remove(&path, "gone").is_err());
        remove(&path, "BN-0600").expect("removed");
        assert_eq!(load(&path).expect("reads").iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["EM-0600-4FL"]);
        remove(&path, "EM-0600-4FL").expect("removed");
        assert!(!path.exists() && load(&path).expect("none").is_empty());
        std::fs::write(&path, "{ not a library").expect("write");
        assert!(add_tool("BN-0600", shipped("BN-0600"), &path).is_err_and(|why| why.contains("my-tools")));
        assert_eq!(std::fs::read_to_string(&path).ok().as_deref(), Some("{ not a library"));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A file over the limit is not read, and none is written that would not
    /// open again: the one that is there stays.
    #[test]
    fn a_file_over_the_limit_is_neither_read_nor_written() {
        let path = library_path(&dir("limit"));
        add_tool("BN-0600", shipped("BN-0600"), &path).expect("added");
        let text = std::fs::read(&path).expect("the file");
        let size = text.len() as u64;
        assert_eq!(load_within(&path, size).map(|t| t.len()), Ok(1), "at the limit");
        assert!(load_within(&path, size - 1).is_err_and(|why| why.contains("byte limit")), "over it");
        let mut tools = load(&path).expect("reads");
        save_within(&path, &tools, size).expect("at the limit");
        tools.push(LibraryTool::bare("Two", shipped("EM-0600-4FL")));
        assert!(save_within(&path, &tools, size).is_err_and(|why| why.contains("would not open again")));
        assert_eq!(std::fs::read(&path).expect("the file"), text, "the file stays");
        let _ = std::fs::remove_dir_all(dir("limit"));
    }

    /// The proof of a save: a tool that would come back different is named.
    #[test]
    fn a_tool_that_would_come_back_different_stops_the_save() {
        let tools = ["EM-0600-4FL", "BN-0600"].map(|n| LibraryTool::bare(n, shipped(n)));
        assert_eq!(kept(&tools, &tools), Ok(()));
        for i in 0..2 {
            let mut back = tools.clone();
            back[i].tool.rpm += 1.0;
            assert!(kept(&tools, &back).is_err_and(|why| why.contains(&tools[i].name)), "a changed one");
        }
        assert!(kept(&tools, &tools[..1]).is_err_and(|why| why.contains("BN-0600")), "a lost one");
        assert!(kept(&tools[..1], &tools).is_err(), "one too many");
    }

    #[test]
    fn a_name_without_a_free_number_is_refused_not_given_twice() {
        let one = shipped("EM-0600-4FL");
        let names = std::iter::once("X".to_owned()).chain((2..10_000).map(|k| format!("X ({k})")));
        let mut tools: Vec<LibraryTool> = names.map(|n| LibraryTool::bare(&n, one.clone())).collect();
        assert!(free_name(&tools, "X").is_err_and(|why| why.contains("'X'")));
        tools.pop();
        assert_eq!(free_name(&tools, "X").as_deref(), Ok("X (9999)"));
    }
}
