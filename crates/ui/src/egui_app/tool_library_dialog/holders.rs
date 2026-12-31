//! #3897 (U6 of #3663): the holders of the tool library: the built-in holder
//! library (`holder_library::library`) with its search words, the tapers in
//! the list's order (the mounted machine's first), and each fact in words:
//! the clamp, the clamping range and the tools that use a holder (`app::tool_body::holder_users`). The page itself is
//! `holder_shelf` (flow v2 slice 34b).
//! Frame cost: the library rows and their search words are built once for
//! each thread.
//! Provenance: our own list over our own holder library; no HSMWorks
//! material involved.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::rc::Rc;

use camcraft_app::component::ComponentKind;
use camcraft_app::component_library::BUILTIN_PREFIX;
use camcraft_app::connection_code::ConnectionCode;
use camcraft_app::holder_library::{self, Clamp, ER_SIZES, HolderEntry};
use camcraft_app::tool_body;
use camcraft_app::units::{self, Unit};

use crate::state::{ComponentGroup, ComponentRow, HolderItem, State};

/// The name of the group of the straight-shank chucks (no taper).
pub(crate) const STRAIGHT: &str = "Straight shank";
/// The group row of the document's own holders.
pub(crate) const USER_HOLDERS: &str = "This document";
/// #4338: the search box's hint, and its accessible name.
pub(crate) const SEARCH: &str = "Search holders";
/// #4389: what Import does.
pub(crate) const IMPORT_HINT: &str =
    "Read a holder file (.camcomponents) and add its holders to this document (one undo step)";

/// One library holder as the list shows it.
#[derive(Clone, Debug)]
pub(crate) struct Row {
    pub entry: HolderEntry,
    pub name: String,
    /// The taper's name, or "" for a straight-shank chuck.
    pub taper: &'static str,
}

thread_local! {
    static ROWS: OnceCell<Rc<Vec<Row>>> = const { OnceCell::new() };
    static ITEMS: OnceCell<Rc<Vec<HolderItem>>> = const { OnceCell::new() };
}

/// The library rows' search words, in the rows' order (built once).
pub(crate) fn items() -> Rc<Vec<HolderItem>> {
    ITEMS.with(|i| {
        Rc::clone(i.get_or_init(|| {
            Rc::new(
                rows()
                    .iter()
                    .map(|r| {
                        let (from, to) = super::holder_view::clamps(&r.entry);
                        let words = format!("{} {} {}", r.name, group_name(r.taper), clamp_text(&r.entry)).to_lowercase();
                        HolderItem { words, from, to, taper: r.taper.to_owned() }
                    })
                    .collect(),
            )
        }))
    })
}

/// A document holder or adapter as the search reads it: its name, its
/// sides and the shank range its workpiece side takes.
pub(super) fn user_item((r, _, _): &ComponentRow) -> Option<HolderItem> {
    if !matches!(crate::state::group_of(&r.component), ComponentGroup::Holders | ComponentGroup::Adapters) {
        return None;
    }
    let (machine, tool) = super::components::sides(&r.component);
    let (from, to) = match r.component.kind() {
        ComponentKind::AdaptiveItem { csw: ConnectionCode::DrillChuck { min_shank, max_shank }, .. } => (*min_shank, *max_shank),
        ComponentKind::AdaptiveItem { csw: ConnectionCode::Er { size }, .. } => {
            let name = format!("ER{size}");
            ER_SIZES.iter().find(|e| e.name == name).map_or((-1.0, -1.0), |e| (e.min_bore, e.max_bore))
        }
        ComponentKind::AdaptiveItem { csw: ConnectionCode::Weldon { d } | ConnectionCode::Cylindrical { d }, .. } => (*d, *d),
        _ => (-1.0, -1.0),
    };
    let words = format!("{} {machine} {tool}", r.component.name()).to_lowercase();
    Some(HolderItem { words, from, to, taper: machine })
}

/// The library's rows, in the library's order (built once).
pub(crate) fn rows() -> Rc<Vec<Row>> {
    ROWS.with(|r| {
        Rc::clone(r.get_or_init(|| {
            Rc::new(
                holder_library::library()
                    .into_iter()
                    .map(|e| Row { name: e.name(), taper: e.taper.map_or("", |t| t.name), entry: e })
                    .collect(),
            )
        }))
    })
}

/// The group name of a taper ("" is the straight-shank group).
pub(crate) fn group_name(taper: &str) -> &str {
    if taper.is_empty() { STRAIGHT } else { taper }
}

/// The taper the mounted machine's spindle takes, if the machine states one.
pub(crate) fn machine_taper(state: &State) -> Option<String> {
    camcraft_app::machine::document_of(&state.world).1.and_then(|m| m.spindle_mount)
}

/// The tapers in the list's order: the machine's first, then the library's.
pub(crate) fn tapers(rows: &[Row], machine: Option<&str>) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for r in rows {
        if !out.contains(&r.taper) {
            out.push(r.taper);
        }
    }
    if let Some(m) = machine
        && let Some(i) = out.iter().position(|t| t.eq_ignore_ascii_case(m))
    {
        let t = out.remove(i);
        out.insert(0, t);
    }
    out
}

/// The document tools that use each holder, by `tool_body::holder_key`.
pub(crate) fn users(state: &State) -> HashMap<String, Vec<String>> {
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    for (tool, r) in tool_body::holder_users(&state.world) {
        out.entry(tool_body::holder_key(&r.entry)).or_default().push(tool);
    }
    out
}

/// The clamp as words: "ER32 collet", "Weldon side lock", "shrink fit".
pub(crate) fn clamp_text(e: &HolderEntry) -> String {
    match e.clamp {
        Clamp::DrillChuck { .. } => holder_library::DRILL_CHUCK.to_owned(),
        Clamp::Er(er) => format!("{} collet", er.name),
        Clamp::Weldon { .. } => "Weldon side lock".to_owned(),
        Clamp::Shrink { .. } => "shrink fit".to_owned(),
        Clamp::Hydraulic { .. } => "hydraulic expansion".to_owned(),
    }
}

/// The shank diameters the holder takes.
pub(crate) fn range_text(e: &HolderEntry, u: Unit) -> String {
    match e.clamp {
        Clamp::DrillChuck { min_shank, max_shank, .. } => format!("{} – {}", units::len(min_shank, u, 2), units::len(max_shank, u, 2)),
        Clamp::Er(er) => format!("{} – {}", units::len(er.min_bore, u, 2), units::len(er.max_bore, u, 2)),
        Clamp::Weldon { bore, .. } | Clamp::Shrink { bore, .. } | Clamp::Hydraulic { bore, .. } => units::len(bore, u, 3),
    }
}

/// The built-in holder New holder copies: the machine taper's ER32 chuck
/// (or its first holder), else BT40 ER32.
pub(crate) fn new_holder_id(rows: &[Row], machine: Option<&str>) -> String {
    let of = |t: &str| {
        let mine: Vec<&Row> = rows.iter().filter(|r| r.taper.eq_ignore_ascii_case(t)).collect();
        mine.iter().find(|r| matches!(r.entry.clamp, Clamp::Er(er) if er.name == "ER32")).or(mine.first()).map(|r| r.name.clone())
    };
    let name = machine.and_then(of).unwrap_or_else(|| "BT40 ER32".to_owned());
    format!("{BUILTIN_PREFIX}holder:{name}")
}

/// A taper section's heading: the taper's name, marked when the mounted
/// machine takes it.
pub(crate) fn taper_label(taper: &str, machine: Option<&str>) -> String {
    let mark = if machine.is_some_and(|m| m.eq_ignore_ascii_case(taper)) { " (the machine's taper)" } else { "" };
    format!("{}{mark}", group_name(taper))
}
