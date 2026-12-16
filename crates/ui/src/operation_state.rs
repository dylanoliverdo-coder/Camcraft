//! One derived state of an operation (#5488): the state word, the move
//! count, the warning count and whether the post will refuse it. The
//! Properties band and pill, the Browser pill and row, and the status line
//! after a generation all read it, so that they never disagree.
//! Provenance: our own code; no HSMWorks material involved.

use camcraft_app::{model, posting_family};
use camcraft_app::operation::{self, HoldInputs, OpStatus, PostHold};
use flecs_ecs::prelude::{Entity, World};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

/// The state word every surface shows (the post gate's own verdict is
/// untouched: this only says what the gate will do).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    /// The tool law refuses the operation, or its setup's machine cannot
    /// run its kind (#5489; reason in `blocked`).
    Blocked,
    /// No toolpath yet.
    Never,
    /// The toolpath is older than its inputs.
    Stale,
    /// The last generation failed for these inputs (#4480; reason in
    /// `failure`). An old toolpath may stay, but it is not current.
    Failed,
    /// Current, and the post refuses it: a warning that stops the post
    /// (`Warning::blocks_post`) or review notes (#6123: the same predicate
    /// as MCP's "unsafe" / "needs_review", `operation::post_hold`).
    PostRefused,
    /// Current, but the generator skipped edge stretches out of reach
    /// (#5942; count in `skipped`). The cut is correct, not complete.
    Incomplete,
    /// Current, with advisory warnings only.
    Review,
    /// Current, no warnings.
    UpToDate,
}

/// The one reading of an operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperationState {
    pub word: Word,
    /// The reason, when `word` is `Blocked`: the tool law's, or the
    /// machine's (`misfit`).
    pub blocked: Option<String>,
    /// The setup's machine cannot run the operation's kind (#5489): the
    /// post refuses it by the same law (`posting_family::misfit`).
    pub misfit: bool,
    /// Why the last generation failed, when `word` is `Failed`.
    pub failure: Option<String>,
    /// Moves of the cached toolpath.
    pub moves: usize,
    /// All live warnings (the cached ones plus the first-traverse recheck,
    /// as verify, MCP and the post read them): the one count of every surface.
    pub warnings: usize,
    /// How many of them stop the post.
    pub refusing: usize,
    /// Review notes that hold the post (`needs_review`).
    pub review: usize,
    /// Entry notes of the path (not warnings; they make the word "Review").
    pub notes: usize,
    /// Edge stretches the path skipped as out of reach (#5942).
    pub skipped: u32,
}

impl OperationState {
    /// Read the operation `e` of `w`, with its post hold computed now.
    #[must_use]
    pub fn of(w: &World, e: &Entity) -> Self {
        Self::with_hold(w, e, operation::post_hold(w, e))
    }

    /// Read the operation `e` of the document, with its post hold from the
    /// per-change cache (#6123; the #2201 frame-cost law): the per-frame
    /// readers (Browser rows, chips, op pages, the Issues card) use this.
    #[must_use]
    pub fn read(state: &crate::state::State, e: &Entity) -> Self {
        let hold = state.checks_cache.holds.get(&state.world, e, state.doc_version);
        Self::with_hold(&state.world, e, hold)
    }

    fn with_hold(w: &World, e: &Entity, hold: PostHold) -> Self {
        let (moves, notes, skipped) = model::with_toolpath(w, e, |tp| {
            (
                tp.path.len(),
                crate::egui_app::approach_page::entry_status_lines(&tp.path.notes).len(),
                tp.path.skipped,
            )
        })
        .unwrap_or((0, 0, 0));
        // #6123: the live hold, the one predicate of MCP, verify and the post.
        let (warnings, refusing, review) = (hold.warnings, hold.blocking, hold.review);
        let misfit_why = posting_family::misfit(w, e);
        let misfit = misfit_why.is_some();
        let blocked = misfit_why.or_else(|| operation::tool_gate::tool_problem_of(w, e));
        let mut failure = None;
        let word = if blocked.is_some() {
            Word::Blocked
        } else {
            match operation::status_of(w, e) {
                OpStatus::Never => Word::Never,
                OpStatus::Stale => Word::Stale,
                OpStatus::Failed => {
                    failure = operation::failure_of(w, e).map(|f| f.message);
                    Word::Failed
                }
                OpStatus::Ok if hold.holds() => Word::PostRefused,
                OpStatus::Ok if skipped > 0 => Word::Incomplete,
                OpStatus::Ok if warnings > 0 || notes > 0 => Word::Review,
                OpStatus::Ok => Word::UpToDate,
            }
        };
        Self { word, blocked, misfit, failure, moves, warnings, refusing, review, notes, skipped }
    }

    /// "93 warnings", "1 warning", or empty without any.
    #[must_use]
    pub fn warning_count_text(&self) -> String {
        match self.warnings {
            0 => String::new(),
            1 => "1 warning".to_owned(),
            n => format!("{n} warnings"),
        }
    }

    /// The warning part of the status line after a generation, built from the
    /// fields: "93 warning(s)", or "93 warning(s), 92 stop the post".
    #[must_use]
    pub fn status_warnings_text(&self) -> String {
        let count = format!("{} warning(s)", self.warnings);
        if self.refusing > 0 { format!("{count}, {} stop the post", self.refusing) } else { count }
    }

    /// The one state word of the operation page's status band (#5502):
    /// "Never generated", "Up to date", "Needs regenerate", "Review", "Post
    /// refused", "Incomplete", "Failed" or "Blocked".
    #[must_use]
    pub fn headline(&self) -> &'static str {
        match self.word {
            Word::Never => "Never generated",
            Word::UpToDate => "Up to date",
            Word::Stale => "Needs regenerate",
            Word::Review => "Review",
            Word::PostRefused => "Post refused",
            Word::Incomplete => "Incomplete",
            Word::Failed => "Failed",
            Word::Blocked => "Blocked",
        }
    }

    /// The explanation of a refusal: how many of the warnings stop the post.
    #[must_use]
    pub fn refusal_line(&self) -> Option<String> {
        (self.word == Word::PostRefused).then(|| {
            if self.refusing == 0 {
                "it needs review before posting".to_owned()
            } else {
                format!("{} of {} warnings stop the post", self.refusing, self.warnings)
            }
        })
    }

    /// The explanation of an incomplete path (#5942): how many edge
    /// stretches the generator skipped.
    #[must_use]
    pub fn incomplete_line(&self) -> Option<String> {
        (self.word == Word::Incomplete).then(|| match self.skipped {
            1 => "Incomplete: 1 edge stretch skipped".to_owned(),
            n => format!("Incomplete: {n} edge stretches skipped"),
        })
    }
}

/// The post hold of each operation, computed once per change, not per
/// frame (#6123): `operation::post_hold` clones the path and runs the live
/// first-traverse recheck. `State` owns it (in the Issues card's caches);
/// the post gate never reads it.
#[derive(Default)]
pub(crate) struct PostHoldCache {
    holds: RefCell<HashMap<Entity, (HoldInputs, PostHold)>>,
    /// The edit revision the entries were computed at. A new revision
    /// clears them all (every entry is stale then), so deleted operations
    /// and earlier documents leave nothing behind.
    at: Cell<Option<u64>>,
    computed: Cell<usize>,
}

impl PostHoldCache {
    /// The hold of `e`, from the cache while its key is unchanged.
    pub(crate) fn get(&self, w: &World, e: &Entity, doc: u64) -> PostHold {
        // The document edit revision bounds the cache. `hold_inputs` also
        // tracks direct world edits and the selected post file.
        if self.at.get() != Some(doc) {
            self.holds.borrow_mut().clear();
            self.at.set(Some(doc));
        }
        let inputs = operation::hold_inputs(w, e);
        if let Some((i, hold)) = self.holds.borrow().get(e)
            && *i == inputs
        {
            return *hold;
        }
        let hold = operation::post_hold(w, e);
        self.computed.set(self.computed.get() + 1);
        self.holds.borrow_mut().insert(*e, (inputs, hold));
        hold
    }

    /// How many holds were computed (the frame-cost test reads it).
    #[cfg(test)]
    pub(crate) fn computed(&self) -> usize {
        self.computed.get()
    }

    /// How many operations hold an entry (the leak test reads it).
    #[cfg(test)]
    pub(crate) fn entries(&self) -> usize {
        self.holds.borrow().len()
    }
}

/// #6108: the operation's estimated time, "est 0:48", by the tool list's
/// law (`camcraft_app::op_time`). Only a current word (up to date, review,
/// post refused) shows one; a stale, failed, blocked or never-generated
/// operation shows no time, not 0.
#[must_use]
pub fn estimate_text(w: &World, e: &Entity, word: Word) -> Option<String> {
    if !matches!(word, Word::UpToDate | Word::Review | Word::PostRefused) {
        return None;
    }
    camcraft_app::op_time::estimate(w, e).map(|t| format!("est {}", camcraft_app::op_time::clock(t.secs())))
}
