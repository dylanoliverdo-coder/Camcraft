//! The command search (#5499, UI revD slice 7a): the commands of the ribbon
//! row, every other row of the command table (#4484) and every operation
//! kind of the machine, found by name, keywords, group and menu path, and run through the one command path of the buttons and menus.
//! Provenance: our own design notes and the revD mockups of 2026-11-29;
//! no HSMWorks material involved.

use crate::state::State;

use super::cmd::{Cmd, text_of, tip_of};
use super::library_menu::{Library, WINDOWS};
use super::op_field_search::{self, FieldRef};
use super::gates::{browser_refusal, disabled_reason, enabled};
use super::run::run_cmd;
use super::table;
use super::row_plan::{RowFacts, left_groups, run_group};

/// The most rows that the result list shows.
pub(in crate::egui_app) const MAX_HITS: usize = 8;

/// One result row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::egui_app) struct Hit {
    pub cmd: Cmd,
    /// A library window (the Library menu's row): a pick opens it. `cmd` then only names the icon.
    pub library: Option<Library>,
    /// The command's name, as on its button.
    pub name: String,
    /// "Ribbon › Group", "File › Row" or the group name: where the command stands.
    pub path: String,
    /// The shortcut hint, empty when the command has no key.
    pub key: String,
    /// The command can run now. A disabled row is listed with `why`.
    pub live: bool,
    pub why: Option<String>,
    /// #6443: a field of the open operation. A pick opens its section and
    /// focuses it; `cmd` then only names the operation's icon.
    pub field: Option<FieldRef>,
}

/// One searchable command: its name and the words that find it.
struct Entry {
    cmd: Cmd,
    library: Option<Library>,
    name: String,
    path: String,
    /// Lower case; the name, the group and the table's words.
    words: String,
}

/// Each command of the ribbon row once, with its group as its place; then
/// each row of the command table that the ribbon does not hold (Settings,
/// Quit, Copy, Paste, Paths, ...), with its menu path; then the kinds that
/// only the Operations menu lists (the multi-axis kinds on a machine without
/// a rotary axis). A "More" button is a place, not a command, so it is not
/// listed; the setups are the Browser's.
fn entries(state: &State) -> Vec<Entry> {
    let mut plan = left_groups(&RowFacts::read(state), &[]);
    plan.push(run_group());
    let mut out: Vec<Entry> = Vec::new();
    for group in plan {
        for c in group.cells.iter().chain(&group.menu).copied() {
            if matches!(c, Cmd::More(_)) || out.iter().any(|e| e.cmd == c) {
                continue;
            }
            let name = text_of(c);
            let path = format!("Ribbon › {}", group.title);
            let mut words = format!("{name} ribbon {}", group.title);
            match c {
                Cmd::Create(i) => words.push_str(&kind_words(i)),
                Cmd::Activate(_) => continue,
                other => {
                    if let Some(r) = table::row_of(other) {
                        words.push_str(&format!(" {} {}", r.id.replace(['.', '_'], " "), r.menu_label.unwrap_or("")));
                        if let Some(m) = r.menu {
                            words.push(' ');
                            words.push_str(m.title());
                        }
                    }
                }
            }
            out.push(Entry { cmd: c, library: None, name, path, words: words.to_lowercase() });
        }
    }
    // The libraries: one entry for each row of the Library menu.
    for w in &WINDOWS {
        let name = w.row.to_owned();
        let words = format!("{name} library libraries").to_lowercase();
        out.push(Entry { cmd: Cmd::Tools, library: Some(w.library), path: format!("Library \u{203a} {name}"), name, words });
    }
    for r in table::TABLE {
        let Some(menu) = r.menu else { continue };
        if out.iter().any(|e| e.cmd == r.cmd) {
            continue;
        }
        let name = text_of(r.cmd);
        // The bar has the File menu only: another title is the group of the command.
        let path = if let Some(place) = browser_place(r.cmd) {
            place.to_owned()
        } else if r.cmd == Cmd::Paths {
            // The switch of the toolpaths is a row of the Display menu of the bottom bar (#9962).
            "Display › Show › All toolpaths".to_owned()
        } else if menu == table::Menu::File { format!("{} › {}", menu.title(), r.menu_label.unwrap_or(r.label)) } else { menu.title().to_owned() };
        // The words of the switch of all toolpaths (#9962): the name that people say.
        let said = if r.cmd == Cmd::Paths { "show paths toolpaths all toolpaths" } else { "" };
        let words = format!(
            "{name} {} {} {} {} {said}",
            menu.title(),
            r.label,
            r.menu_label.unwrap_or(""),
            r.id.replace(['.', '_'], " ")
        );
        out.push(Entry { cmd: r.cmd, library: None, name, path, words: words.to_lowercase() });
    }
    let machine = camcraft_app::part_in_spindle::active_work_kind(&state.world);
    for (section, kinds) in super::menu_rows::sections(machine) {
        for c in kinds.into_iter().map(Cmd::Create) {
            if out.iter().any(|e| e.cmd == c) {
                continue;
            }
            let Cmd::Create(i) = c else { continue };
            let name = text_of(c);
            let words = format!("{name} operations{}", kind_words(i));
            // The bar has the File menu only: show the section name without a menu prefix.
            out.push(Entry { cmd: c, library: None, name, path: section.label().to_owned(), words: words.to_lowercase() });
        }
    }
    out
}

/// Where the commands that left the Operations menu stand now (#9962): the Browser's rows of the
/// setup, not a menu that the bar does not draw.
fn browser_place(cmd: Cmd) -> Option<&'static str> {
    match cmd {
        Cmd::Stock => Some("Browser › Stock (row of the setup)"),
        Cmd::Origin => Some("Browser › Work zero (row of the setup)"),
        Cmd::Setups => Some("Ribbon › Setup"),
        _ => None,
    }
}

/// The words of a kind beside its caption: its full name and its section's.
fn kind_words(i: usize) -> String {
    camcraft_app::operation::KindInfo::ALL.get(i).map_or_else(String::new, |k| format!(" {} {}", k.label, k.section.label()))
}

/// Why a command cannot run now: the reason that its button gives.
fn why_of(c: Cmd, state: &State) -> Option<String> {
    if enabled(c, state) {
        return None;
    }
    let why = match (disabled_reason(c, state), browser_refusal(c, state)) {
        (Some(w), _) => w.to_owned(),
        (None, Some(w)) => w.to_owned(),
        (None, None) => tip_of(c, state).split('\t').next().unwrap_or_default().to_owned(),
    };
    Some(why)
}

/// The rank of an entry for `query` (lower is better); `None` when a word
/// of the query is not in the entry at all.
fn rank(e: &Entry, query: &str) -> Option<u8> {
    let name = e.name.to_lowercase();
    if !query.split_whitespace().all(|w| e.words.contains(w)) {
        return None;
    }
    Some(if name.starts_with(query) {
        0
    } else if name.split_whitespace().any(|w| w.starts_with(query)) {
        1
    } else if name.contains(query) {
        2
    } else {
        3
    })
}

/// The commands that `query` finds, best first, at most `MAX_HITS`. An
/// empty query finds none.
pub(in crate::egui_app) fn hits(state: &State, query: &str) -> Vec<Hit> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    // #6443: the open operation's fields come first.
    let (kind, fields) = op_field_search::find(state, &q);
    let field_hits = fields.into_iter().filter_map(|f| {
        let ix = camcraft_app::operation::KindInfo::ALL.iter().position(|k| Some(k.ty) == kind)?;
        Some(Hit {
            cmd: Cmd::Create(ix),
            library: None,
            name: f.label.to_owned(),
            path: f.path(),
            key: String::new(),
            live: true,
            why: None,
            field: Some(f),
        })
    });
    let mut found: Vec<(u8, usize, Entry)> = entries(state)
        .into_iter()
        .enumerate()
        .filter_map(|(at, e)| rank(&e, &q).map(|r| (r, at, e)))
        .collect();
    found.sort_by_key(|(r, at, _)| (*r, *at));
    field_hits
        .chain(found.into_iter().map(|(_, _, e)| e).map(|e| {
            let why = e.library.map_or_else(|| why_of(e.cmd, state), |l| super::library_menu::refusal(state, l).map(str::to_owned));
            Hit {
                cmd: e.cmd,
                library: e.library,
                key: if e.library.is_some_and(|l| l != Library::Tools) { String::new() } else { table::key_hint(e.cmd).unwrap_or_default() },
                live: why.is_none(),
                why,
                name: e.name,
                path: e.path,
                field: None,
            }
        }))
        .take(MAX_HITS)
        .collect()
}

/// [`run`] for the bar: a library that is open comes to the front, as its menu row does it (one
/// path with `library_menu::open`), and every library says "the window is open".
pub(in crate::egui_app) fn run_in(ctx: &egui::Context, state: &mut State, hit: &Hit) -> bool {
    let Some(library) = hit.library else { return run(state, hit) };
    if let Some(why) = super::library_menu::refusal(state, library) {
        *state.status = format!("{}: {why}", hit.name);
        return false;
    }
    if super::library_menu::open(ctx, state, library) {
        *state.status = format!("{}: the window is open", hit.name);
    }
    true
}

/// Run a result through the command path of its button. A command
/// that cannot run now does not run: the status line names why. Returns
/// whether the command ran.
pub(in crate::egui_app) fn run(state: &mut State, hit: &Hit) -> bool {
    // #6443: a field of the open operation: open its section, run nothing.
    if let Some(f) = hit.field {
        op_field_search::open_section(state, f);
        return true;
    }
    if let Some(library) = hit.library {
        if let Some(why) = super::library_menu::refusal(state, library) {
            *state.status = format!("{}: {why}", hit.name);
            return false;
        }
        if super::library_menu::open_in(state, library) {
            *state.status = format!("{}: the window is open", hit.name);
        }
        return true;
    }
    if let Some(why) = why_of(hit.cmd, state) {
        *state.status = format!("{}: {why}", hit.name);
        return false;
    }
    run_cmd(hit.cmd, state);
    true
}
