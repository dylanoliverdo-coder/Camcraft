//! #9589: the lasting sentence when the device cannot draw the cut stock.
//! The status line is replaced by the next command. This sentence stays on
//! its own toast while a simulation shows the uncut stock. A browser
//! names the desktop program. A native window says the simulation still
//! runs, because the user is already there.
//!
//! The refusal belongs to the window and its device, not to one document:
//! `State::swap_application` carries the sentence to each project tab. It
//! goes only when the cut stock is drawn, or when a working eye is asked
//! for no cut stock ([`after_frame`]). The toast is painted only while a
//! simulation shows the raw block in place of a cut stock ([`shown`]).
//! Provenance: our own words for the window. No vendor manual text.

use crate::state::State;

pub(crate) use super::view_notices::STATUS_CHARS;

/// The sentence the window keeps. The device error is shortened so the
/// solution still fits the toast ([`STATUS_CHARS`]).
pub(crate) fn sheet_stand_line(browser: bool, err: &str) -> String {
    let (head, tail) = if browser {
        (
            "the cut stock cannot be drawn, the uncut stock shows: ",
            "Use the desktop program to examine the cut stock.",
        )
    } else {
        (
            "the cut stock cannot be drawn on this computer, the uncut stock shows: ",
            "The simulation still runs.",
        )
    };
    let glue = ". ";
    let fixed = head.chars().count() + glue.chars().count() + tail.chars().count();
    let err_fit = fit_chars(err, STATUS_CHARS.saturating_sub(fixed));
    format!("{head}{err_fit}{glue}{tail}")
}

/// Write the lasting sentence. The status line still hears it once; the
/// next command replaces that line, and the toast does not.
pub(crate) fn say_sheet_stands(state: &mut State, err: &str) {
    let line = sheet_stand_line(state.stock_notice_browser, err);
    if state.sheet_stand != line {
        state.sheet_stand.clone_from(&line);
    }
    state.say_once(&line);
}

/// The eye's answer for one frame (`StockEye::prepare`): is the cut stock
/// drawn? `asked` says that the view asked for one. An answer of `Ok(false)`
/// with a stock asked for is a picture that is not ready, or a refusal that
/// was said before: the uncut stock still shows, so the sentence stays. With
/// no stock asked for the eye forgets its refusal, and says it again.
pub(crate) fn after_frame(state: &mut State, asked: bool, answer: Result<bool, String>) -> bool {
    match answer {
        Ok(drawn) => {
            if drawn || !asked {
                state.sheet_stand.clear();
            }
            drawn
        }
        Err(err) => {
            say_sheet_stands(state, &err);
            false
        }
    }
}

/// Is the sentence on the view now? Only while a simulation is open, the
/// display draws faces and the raw block stands in the stock's slot of the
/// scene ([`raw_block_drawn`]): else the sentence is not true, or no cut
/// stock is expected and the uncut stock misleads nobody.
pub(crate) fn shown(state: &State) -> bool {
    !state.sheet_stand.is_empty()
        && state.sim.is_some()
        && !state.display.is_wireframe()
        && crate::play_setup::seen(state, || raw_block_drawn(state))
}

/// Does the scene draw the raw stock block of the active setup? The same
/// questions as the stock's slot in `world::collect_parts`: the stock is not
/// hidden, no Deviate sheet takes the slot (it is the stock after the
/// program, drawn without an eye too), and the document has a stock. The
/// slot's third guest, the extracted mesh (`machined::mesh`), stands only
/// while no simulation is open, so [`shown`] never meets it.
fn raw_block_drawn(state: &State) -> bool {
    use camcraft_app::{model, setup};
    if state.active_stock_hidden() || crate::play_setup::verdict(state).is_some() {
        return false;
    }
    let name = setup::stock_entity_name(&state.world, setup::active(&state.world).as_deref());
    model::find_by_name(&state.world, &name).is_some_and(|e| model::is_stock(&state.world, &e))
}

/// `text` in at most `room` characters. A cut keeps a final ellipsis.
fn fit_chars(text: &str, room: usize) -> String {
    if text.chars().count() <= room {
        return text.to_owned();
    }
    let Some(keep) = room.checked_sub(1) else {
        return String::new();
    };
    let mut out: String = text.chars().take(keep).collect();
    out.push('\u{2026}');
    out
}
