//! #5892: the floating viewport toolbar's button set - the default set, the
//! catalogue a person chooses from, the add / remove / reorder / reset edits
//! and the one press door. The set is a per-user preference (`prefs.json`
//! key `viewportToolbar`, command-table ids), never part of a project.
//!
//! Provenance: our own design from issue #5892 and published CAD viewport
//! practice (standard views, orbit, pan, zoom, fit); no vendor material.
//! The default set and the reason for each button are in
//! `docs/decisions/5892-viewport-toolbar-default-set.md`.

use super::panes::{self, Cmd};
use super::viewport_bar::Nav;
use crate::state::State;

/// The most buttons the bar holds: the pill must fit a 1024-wide window.
pub(crate) const MAX_ITEMS: usize = 12;

/// The default set: view and orientation controls first (the standard
/// views, the isometric, orbit, pan, zoom, fit to view), then the switch of
/// all toolpaths (#9962: it had no other place than the Browser's View
/// drop-down and the command search).
pub(crate) const DEFAULT: [Nav; 9] =
    [Nav::Front, Nav::Top, Nav::Right, Nav::Iso, Nav::Orbit, Nav::Pan, Nav::Zoom, Nav::Frame, Nav::Paths];

/// Every button a person may put on the bar, in the order the settings
/// page offers them: views, then tools, then display, then job commands.
pub(crate) const CATALOGUE: [Nav; 17] = [
    Nav::Front,
    Nav::Back,
    Nav::Left,
    Nav::Right,
    Nav::Top,
    Nav::Bottom,
    Nav::Iso,
    Nav::Orbit,
    Nav::Pan,
    Nav::Zoom,
    Nav::Frame,
    Nav::Projection,
    Nav::Wire,
    Nav::Paths,
    Nav::Generate,
    Nav::Simulate,
    Nav::Post,
];

/// The command-table command that a button runs: the ribbon's own command
/// where the table has one, else the row of `Cmd::Nav`. `None` for the
/// kinds that are not toolbar buttons (the Display button, the Display
/// menu's tools).
#[must_use]
pub(in crate::egui_app) fn cmd_of(kind: Nav) -> Option<Cmd> {
    match kind {
        Nav::Frame => Some(Cmd::Frame),
        Nav::Paths => Some(Cmd::Paths),
        Nav::Projection => Some(Cmd::Projection),
        Nav::Generate => Some(Cmd::Run),
        Nav::Simulate => Some(Cmd::Simulate),
        Nav::Post => Some(Cmd::Post),
        Nav::Front | Nav::Back | Nav::Left | Nav::Right | Nav::Top | Nav::Bottom | Nav::Iso | Nav::Wire
        | Nav::Orbit | Nav::Pan | Nav::Zoom => Some(Cmd::Nav(kind)),
        Nav::Display | Nav::Axes | Nav::PickThrough | Nav::Move | Nav::Rotate => None,
    }
}

/// The eye direction of a standard view (world axes, Z up): the camera
/// looks at the model from that side. `None` for the other kinds.
#[must_use]
pub(crate) fn view_dir(kind: Nav) -> Option<[f64; 3]> {
    match kind {
        Nav::Front => Some([0.0, -1.0, 0.0]),
        Nav::Back => Some([0.0, 1.0, 0.0]),
        Nav::Left => Some([-1.0, 0.0, 0.0]),
        Nav::Right => Some([1.0, 0.0, 0.0]),
        Nav::Top => Some([0.0, 0.0, 1.0]),
        Nav::Bottom => Some([0.0, 0.0, -1.0]),
        _ => None,
    }
}

/// The stored id of a button: its command-table row id.
#[must_use]
pub(crate) fn id_of(kind: Nav) -> Option<&'static str> {
    let cmd = cmd_of(kind)?;
    panes::TABLE.iter().find(|r| r.cmd == cmd).map(|r| r.id)
}

/// The button of a stored id; `None` for an id this build does not know.
#[must_use]
pub(crate) fn nav_of_id(id: &str) -> Option<Nav> {
    CATALOGUE.iter().copied().find(|k| id_of(*k) == Some(id))
}

/// The buttons now on the bar, in order: the person's choice, or the
/// default set. An id this build does not know, a repeat, and any button
/// past `MAX_ITEMS` are left out (a newer build's file still reads). A
/// non-empty list of which no id is known reads as the default set, not as
/// an empty bar; the stored list stays as it is until the person edits.
/// An explicit empty list is a choice and stays empty.
#[must_use]
pub(crate) fn items(state: &State) -> Vec<Nav> {
    let Some(ids) = &state.viewport_toolbar else { return DEFAULT.to_vec() };
    let mut out: Vec<Nav> = Vec::new();
    for kind in ids.iter().filter_map(|id| nav_of_id(id)) {
        if !out.contains(&kind) && out.len() < MAX_ITEMS {
            out.push(kind);
        }
    }
    if out.is_empty() && !ids.is_empty() {
        return DEFAULT.to_vec();
    }
    out
}

/// The default pill's buttons, Display first (tests).
#[cfg(test)]
pub(crate) fn default_bar() -> Vec<Nav> {
    std::iter::once(Nav::Display).chain(DEFAULT).collect()
}

/// True while the bar is the default set (nothing to reset).
#[cfg(test)]
#[must_use]
pub(crate) fn is_default(state: &State) -> bool {
    items(state) == DEFAULT
}

/// Keep `list` as the person's choice and write the preference. A list
/// equal to the default is stored as "no choice", so a later default set
/// still reaches a person who never changed the bar.
pub(crate) fn set(state: &mut State, list: &[Nav]) {
    state.viewport_toolbar = if list == DEFAULT {
        None
    } else {
        Some(list.iter().filter_map(|k| id_of(*k)).map(str::to_owned).collect())
    };
    state.persist_prefs();
}

/// Put `kind` at the end of the bar. Refused by name when the bar is full
/// or the button is already on it.
pub(crate) fn add(state: &mut State, kind: Nav) {
    let mut list = items(state);
    if !CATALOGUE.contains(&kind) || list.contains(&kind) {
        *state.status = format!("{} is already on the toolbar", super::viewport_bar::label(kind));
    } else if list.len() >= MAX_ITEMS {
        *state.status = format!("the toolbar holds {MAX_ITEMS} buttons - remove one first");
    } else {
        list.push(kind);
        set(state, &list);
    }
}

/// Take `kind` off the bar.
pub(crate) fn remove(state: &mut State, kind: Nav) {
    let mut list = items(state);
    list.retain(|k| *k != kind);
    set(state, &list);
}

/// Move `kind` one place left (`-1`) or right (`1`); the ends stay put.
pub(crate) fn shift(state: &mut State, kind: Nav, by: isize) {
    let mut list = items(state);
    let Some(at) = list.iter().position(|k| *k == kind) else { return };
    let to = at.saturating_add_signed(by).min(list.len().saturating_sub(1));
    list.swap(at, to);
    set(state, &list);
}

/// Bring the default set back and forget the choice.
pub(crate) fn reset(state: &mut State) {
    set(state, &DEFAULT);
    *state.status = String::from("viewport toolbar: default buttons restored");
}

/// True when the button's command is live (the ribbon would not grey it).
#[must_use]
pub(crate) fn live(state: &State, kind: Nav) -> bool {
    cmd_of(kind).is_none_or(|c| panes::enabled(c, state))
}

/// The one press door: a toolbar button runs its command-table command, the
/// same call as the ribbon cell, so the effect lives in `crate::actions`
/// once. A command that the ribbon would grey out says why on the status
/// line instead of doing nothing. The Display button has no command: it
/// keeps its own act.
pub(crate) fn press(state: &mut State, kind: Nav) {
    let Some(cmd) = cmd_of(kind) else {
        super::viewport_bar::act(state, kind);
        return;
    };
    if panes::enabled(cmd, state) {
        panes::run_cmd(cmd, state);
    } else {
        let why = panes::disabled_reason(cmd, state).unwrap_or("not available now");
        *state.status = format!("{}: {why}", super::viewport_bar::label(kind));
    }
}
