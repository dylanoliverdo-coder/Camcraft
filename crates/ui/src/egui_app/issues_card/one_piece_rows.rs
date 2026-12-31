//! The Issues row of a piece whose setups do not say one material (#9632,
//! `camcraft_app::stock_one_piece`). With two materials the post is held. With a setup that states
//! none it is a review, and nothing is held. Each button is one answer in one undo step: a material
//! for the piece, or the own stock for a setup that is another piece.
//!
//! The pieces are read once for each change of the document (the #2238 frame-cost rule in
//! `crates/ui/AGENTS.md`). An answer names the piece that the user saw. The live session can change
//! the document between the drawing and the click; then the command writes nothing and says so.
//! Provenance: our own code; no HSMWorks material involved.

use std::sync::{Arc, Mutex, PoisonError};

use camcraft_app::commands::CommandError;
use camcraft_app::commands::piece_material::{CHANGED, give_material, keep_own_stock};
use camcraft_app::stock_one_piece::{self, Piece};
use camcraft_app::tools::WorkMaterial;
use egui::Ui;

use super::rows::{Fix, IssueRow, Level, Say};
use crate::egui_app::layout::kit_button;
use crate::state::{ErrorScope, State, UiTarget};

/// The document, its revision, and its pieces with a row.
type Found = (u64, u64, Arc<Vec<Piece>>);

/// The one reading, replaced when the document changes.
#[derive(Default)]
pub(crate) struct Pieces(Mutex<Option<Found>>);

/// The pieces of the document with a row, those without a hold too.
pub(crate) fn pieces(state: &State) -> Arc<Vec<Piece>> {
    let key = (state.history.identity(), state.doc_version);
    let mut slot = state.checks_cache.pieces.0.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((id, docs, found)) = slot.as_ref()
        && (*id, *docs) == key
    {
        return Arc::clone(found);
    }
    let _span = crate::frame_cost::span("issues_one_piece");
    let found = Arc::new(stock_one_piece::pieces(&state.world));
    *slot = Some((key.0, key.1, Arc::clone(&found)));
    found
}

/// The lines of the stock page of `setup`: the other material, and how to say that it is another piece.
pub(crate) fn page_note(state: &State, setup: &str) -> Option<String> {
    let ask = pieces(state).iter().find_map(|piece| piece.pick_line(setup));
    let lines: Vec<String> = note(state, Some(setup)).into_iter().chain(ask).collect();
    (!lines.is_empty()).then(|| lines.join(" "))
}

/// What the page of `setup` says about the other material.
pub(crate) fn note(state: &State, setup: Option<&str>) -> Option<String> {
    pieces(state).iter().find_map(|piece| piece.note(setup?))
}

/// What a button of the row does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    /// Each stock of the piece gets this material.
    Material(WorkMaterial),
    /// The setup starts from its own stock.
    OwnStock,
    /// Open the stock page of the setup that has none: there is no place for the material.
    CheckStock,
}

/// An answer to the piece that the user saw, and the document that it was in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Ask {
    document: String,
    piece: Piece,
    answer: Option<Answer>,
}

impl Ask {
    /// The setup that the block is of.
    pub(crate) fn setup(&self) -> &str {
        self.piece.0.first().map_or("", |s| &s.setup)
    }

    /// The answers, in the order that they are read.
    pub(crate) fn answers(&self) -> Vec<Answer> {
        let piece = &self.piece;
        let materials = piece.materials().into_iter().filter(|m| piece.why_not(*m).is_none()).map(Answer::Material);
        let own = piece.with_own_stock().map(|_| Answer::OwnStock);
        materials.chain(own).chain(piece.without_stock().map(|_| Answer::CheckStock)).collect()
    }

    fn words(&self, answer: Answer) -> String {
        match answer {
            Answer::Material(m) if self.piece.is_held() => {
                format!("{} for {}", m.label(), if self.piece.stating().len() == 2 { "both" } else { "all" })
            }
            Answer::Material(m) => format!("{} for {}", m.label(), stock_one_piece::list(&self.piece.to_change(m))),
            Answer::OwnStock => format!("{} has its own stock", self.piece.with_own_stock().unwrap_or_default()),
            Answer::CheckStock => "Check stock".to_owned(),
        }
    }

    fn hover(&self, answer: Answer) -> String {
        match answer {
            Answer::Material(m) => format!("{} (one undo step)", self.piece.way(m).replacen("state", "State", 1)),
            Answer::OwnStock => format!("It is another piece: {} starts from its own stock (one undo step)", self.piece.with_own_stock().unwrap_or_default()),
            Answer::CheckStock => format!("Open the stock of {}: it has none to state a material on", self.piece.without_stock().unwrap_or_default()),
        }
    }
}

#[cfg(test)]
pub(crate) fn answered(ask: &Ask, answer: Answer) -> Ask {
    Ask { answer: Some(answer), ..ask.clone() }
}

#[cfg(test)]
pub(crate) fn in_document(ask: &Ask, document: &str) -> Ask {
    Ask { document: document.to_owned(), ..ask.clone() }
}

pub(crate) fn rows(state: &State) -> Vec<IssueRow> {
    let row = |piece: &Piece| {
        let ask = Ask { document: state.document_key(), piece: piece.clone(), answer: None };
        let (level, say) = if piece.is_held() { (Level::Failed, Say::stops()) } else { (Level::Review, Say::default()) };
        // A material without a button: a setup beside the piece has the same stock.
        let shared = piece.materials().into_iter().filter(|_| piece.without_stock().is_none()).find_map(|m| piece.why_not(m));
        // One pick is not enough, so there is no button for it: the closed row says what to do.
        let more = shared.or_else(|| piece.each_pick().map(str::to_owned));
        IssueRow {
            level,
            cause: format!("{}.", piece.problem().replacen("one", "One", usize::from(piece.is_held()))),
            fix: Fix::OnePiece(Box::new(ask)),
            op: None,
            say: Say { title: Some(format!("{}.", piece.title())), facts: more.map_or_else(|| piece.facts(), |why| format!("{}; {why}", piece.facts())), ..say },
        }
    };
    pieces(state).iter().map(row).collect()
}

/// The buttons of the row, from right to left. The one that was clicked, with the piece as it was
/// drawn before the pointer went down.
pub(super) fn buttons(ui: &mut Ui, ask: &Ask) -> Option<Fix> {
    let mut clicked = None;
    for answer in ask.answers().into_iter().rev() {
        let button = kit_button(ui, true, false, ask.words(answer)).on_hover_ui(|ui| {
            ui.label(ask.hover(answer));
        });
        let drawn = button.id.with("one-piece-drawn");
        let now = Ask { answer: Some(answer), ..ask.clone() };
        if button.clicked() {
            clicked = Some(ui.data(|d| d.get_temp::<Ask>(drawn)).unwrap_or(now));
        } else if !button.is_pointer_button_down_on() {
            ui.data_mut(|d| d.insert_temp(drawn, now));
        }
    }
    clicked.map(|ask| Fix::OnePiece(Box::new(ask)))
}

/// Run an answer: one command, or a refusal that says what changed.
pub(super) fn run(state: &mut State, ask: Ask) {
    let again = ask.clone();
    if state.hold_for_typing(move |s| run(s, again)) {
        return;
    }
    let Some(answer) = ask.answer else { return };
    if answer == Answer::CheckStock {
        return state.show_in(ask.piece.without_stock().unwrap_or_default(), UiTarget::Stock);
    }
    // The entities of another document can have the same names and numbers.
    let made = if ask.document != state.document_key() {
        Err(CommandError::Invalid(CHANGED.to_owned()))
    } else {
        match answer {
            Answer::Material(m) => give_material(&state.world, &mut state.history, &ask.piece, m),
            Answer::OwnStock => keep_own_stock(&state.world, &mut state.history, &ask.piece, ask.piece.with_own_stock().unwrap_or_default()).map(|()| 0),
            Answer::CheckStock => return,
        }
    };
    match made {
        Ok(seeded) => {
            state.doc_version += 1;
            let seeds = if seeded > 0 { format!(" - cutting data seeded on {seeded} operation(s)") } else { String::new() };
            *state.status = format!("{}{seeds}", ask.words(answer));
        }
        Err(err) => state.refuse(ErrorScope::Setup, err.to_string()),
    }
}
