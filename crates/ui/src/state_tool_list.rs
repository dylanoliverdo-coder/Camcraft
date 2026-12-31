//! #4335 (U9 of #3663): the tool list's rows and the search's hits, kept
//! by State; `tool_library_dialog::list_rows` builds them. Frame cost (`crates/ui/AGENTS.md`): the rows of the shown
//! source (Document or Catalog) are read once for each document version;
//! `rev` moves only when that read differs. The hits are built again only
//! when `rev`, the search text or the document's unit changes, and the
//! hits of "My library" only when the library read, the text or the unit
//! changes. A still frame reads and builds nothing (`ListBuilds`).
//! Provenance: our own caches over our own tool records; no HSMWorks
//! material involved.

use std::rc::Rc;

use camcraft_app::tools::Tool;
use camcraft_app::units::Unit;

use super::ToolSource;

/// What a row's holder is (#7024).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HolderKind {
    /// A reference to a holder of the library.
    Linked,
    /// A drawn profile.
    Drawn,
    /// The body of the tool's component stack.
    Assembly,
    /// Any other body (an imported mesh).
    Body,
}

/// The holder of a document row (#7024).
#[derive(Clone, Debug, PartialEq)]
pub struct RowHolder {
    pub kind: HolderKind,
    /// The library entry's name, or what the holder is in words.
    pub name: String,
    /// The gauge length plus the stick-out (mm); only a library reference
    /// states one, and it is never read off an outline.
    pub gauge: Option<f64>,
    /// The body stands in the turning tool frame.
    pub lathe: bool,
    /// #828: the machine's default holder, not one that the user picked.
    pub assumed: bool,
}

/// One row of the tool list.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolRow {
    pub name: String,
    pub tool: Tool,
    /// The tool number (a document row only).
    pub number: Option<u32>,
    /// The holder on the tool (a document row only); `None` without one.
    pub holder: Option<RowHolder>,
    /// The document has a tool of this name.
    pub in_document: bool,
    /// #7637: the document has this very tool, as it was saved or shipped, or as
    /// it would land now. A tool of the document is its own.
    pub same: bool,
    /// Flow v2 slice 35: a tool of the user's own library file.
    pub mine: bool,
    /// The row's text for the search, lowered.
    pub(crate) text: String,
}

impl ToolRow {
    /// What a list page selects it by: its name, or "mine:<name>" (a tool of
    /// the user can have the name of a shipped one).
    #[must_use]
    pub fn id(&self) -> String {
        if self.mine { format!("mine:{}", self.name) } else { self.name.clone() }
    }

    /// Another tool of the document has the name of this one: the two are
    /// compared before one is used.
    #[must_use]
    pub fn name_taken(&self) -> bool {
        self.in_document && !self.same
    }
}

/// The rows of a source with the rows that match the search.
pub struct ToolHits {
    pub rows: Rc<Vec<ToolRow>>,
    /// The indexes of the rows that match the search, in the rows' order.
    pub hits: Vec<usize>,
}

/// The reads and builds of the caches (the counter tests read them).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ListBuilds {
    pub reads: u64,
    pub hits: u64,
    pub library_hits: u64,
}

pub(crate) type HitsKey = (u64, String, Unit);
pub(crate) type LibraryKey = (u64, String, Unit);

/// The caches of the tool list.
#[derive(Default)]
pub struct ToolListCache {
    pub(crate) read_at: Option<(u64, ToolSource)>,
    pub(crate) rev: u64,
    pub(crate) rows: Rc<Vec<ToolRow>>,
    pub(crate) hits: Option<(HitsKey, Rc<ToolHits>)>,
    pub(crate) library: Option<(LibraryKey, Rc<Vec<usize>>)>,
    pub(crate) builds: ListBuilds,
    /// Flow v2 slice 34a: the list page as last built from the hits.
    pub(crate) shelf: crate::egui_app::tool_library_dialog::shelf_rows::Cache,
    /// Flow v2 slice 35: the user's own tools as last read.
    pub mine: crate::egui_app::tool_library_dialog::my_tools::Mine,
    /// Flow v2 slice 34b: the holder list as last built.
    pub(crate) holders: crate::egui_app::tool_library_dialog::holder_shelf::Cache,
    /// A field of the window had the keyboard when it drew last, and the
    /// commands that wait until it gave its number (`state_tool_door`).
    pub(crate) typing: bool,
    pub(crate) waiting: Vec<super::CommandKind>,
}

impl ToolListCache {
    /// The reads and builds so far.
    #[must_use]
    pub fn builds(&self) -> ListBuilds {
        self.builds
    }
}

