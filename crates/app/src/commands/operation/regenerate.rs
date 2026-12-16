//! Regenerate every stale operation as one command, all at once or one
//! round at a time for a background worker.
//!
//! Provenance: our own domain model, following the same command pattern
//! as the import/stock siblings.

use flecs_ecs::prelude::World;

use super::generate::{Staged, stage_generation};
use crate::commands::{Command, CommandError, GenerateOperation};
use crate::model;
use crate::operation;

/// The M3.1 payoff command: one click brings the job current after a
/// model revision, instead of rebuilding it op by op. Construction
/// decides everything - it finds the Stale operations in program order
/// and runs each generator exactly as `GenerateOperation` would
/// (validate early, errors still land here) - so `apply` and `invert`
/// are the batch's pure writes. An operation whose regeneration fails is
/// SKIPPED, not fatal: one broken pick must not block the rest of the
/// job (never crash, never gouge - the failed op keeps its old cache and
/// its STALE tag, honestly). Undo inverts the whole batch in reverse,
/// one undo unit for one user action, and operations that were only
/// skipped were never touched, so nothing needs restoring for them.
pub struct RegenerateAll {
    parts: Vec<GenerateOperation>,
    skipped: Vec<(String, String)>,
}

impl RegenerateAll {
    /// Runs every stale operation's generator against the current world.
    /// `Never` and `Ok` operations are left alone - this command is for
    /// what a revision invalidated, not for first-time generation.
    ///
    /// Rounds (#145): an op whose verdict reads the program ahead (#109)
    /// is stamped against its predecessors' cached paths, so one frozen
    /// batch would leave it Stale behind a predecessor regenerated in
    /// the same batch. Each round stages the Stale ops in program order
    /// (M5.3 B: all world reads first, then the jobs through rayon,
    /// ordered), and the next round reads its results; the loop stops
    /// when nothing new is Stale, capped at the op count. The world is
    /// untouched until `apply` replays the whole batch - one undo unit.
    /// An op still Stale at the cap is named in `skipped`.
    ///
    /// This is [`RegenerateBatch`] driven to the end on this thread.
    pub fn new(world: &World) -> Self {
        RegenerateBatch::new(world).run_here(world)
    }

    /// #6721: as [`new`](Self::new), but the Stale operations named in
    /// `spared` are left as they are (the ops that were Stale before a
    /// linked model's update: a cause the user has not acted on yet).
    /// Rounds, skips and the one undo unit are `new`'s.
    pub fn sparing(world: &World, spared: Vec<String>) -> Self {
        RegenerateBatch::new(world).sparing(spared).run_here(world)
    }

    /// Nothing will be written: the UI skips the history entirely then.
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    /// How many distinct operations the batch regenerates (an op a
    /// later round re-ran counts once).
    pub fn regenerated(&self) -> usize {
        let mut names: Vec<&str> = self.parts.iter().map(GenerateOperation::name).collect();
        names.sort_unstable();
        names.dedup();
        names.len()
    }

    /// The names whose generators refused, with the refusal text.
    pub fn skipped(&self) -> &[(String, String)] {
        &self.skipped
    }
}

impl Command for RegenerateAll {
    fn apply(&self, world: &World) {
        for part in &self.parts {
            part.apply(world);
        }
    }

    fn invert(&self, world: &World) {
        for part in self.parts.iter().rev() {
            part.invert(world);
        }
    }
}

/// `RegenerateAll` split into rounds for a background worker: each
/// round is staged on the world's thread ([`next_round`](Self::next_round)),
/// generated on any thread ([`RegenerateRound::finish`]) and landed on the
/// world's thread again ([`land`](Self::land)). Between those calls the
/// world is as the caller left it: a round's reads see the earlier
/// rounds' results, which are written for the reads and taken back in the
/// same call. [`finish`](Self::finish) gives the one undoable command.
pub struct RegenerateBatch {
    parts: Vec<GenerateOperation>,
    /// #4444 S2: where each landed round starts in `parts`.
    starts: Vec<usize>,
    skipped: Vec<(String, String)>,
    /// #6721: Stale operations this batch leaves alone.
    spared: Vec<String>,
    rounds: usize,
    cap: usize,
    done: bool,
}

/// One round's staged jobs: no world in them, so they can go to a worker.
pub struct RegenerateRound(Vec<Staged>);

/// One round's results, to land with [`RegenerateBatch::land`].
pub struct FinishedRound(Vec<(String, Result<GenerateOperation, CommandError>)>);

impl RegenerateBatch {
    #[must_use]
    pub fn new(world: &World) -> Self {
        let cap = crate::setup::operation_order(world).len().max(1);
        Self { parts: Vec::new(), starts: Vec::new(), skipped: Vec::new(), spared: Vec::new(), rounds: 0, cap, done: false }
    }

    /// #6721: leave the Stale operations named in `spared` alone. They are
    /// never staged and never named as skipped; an op that goes Stale in a
    /// round (a later op whose program ahead moved) is still regenerated.
    #[must_use]
    pub fn sparing(mut self, spared: Vec<String>) -> Self {
        self.spared = spared;
        self
    }

    /// Every round on this thread, then [`finish`](Self::finish).
    #[must_use]
    pub fn run_here(mut self, world: &World) -> RegenerateAll {
        while let Some(round) = self.next_round(world) {
            self.land(round.finish());
        }
        self.finish(world)
    }

    /// Stage the next round against the world with the earlier rounds'
    /// results in it. `None` when the batch is complete: nothing was staged
    /// (or refused at the stage door) this round, or the cap is reached.
    pub fn next_round(&mut self, world: &World) -> Option<RegenerateRound> {
        if self.done || self.rounds >= self.cap {
            self.done = true;
            return None;
        }
        for part in &self.parts {
            part.apply(world);
        }
        let (staged, attempted) = stage_round(world, &self.spared, &mut self.skipped);
        for part in self.parts.iter().rev() {
            part.invert(world);
        }
        self.rounds += 1;
        // Stop only when nothing was STAGED (#153 re-review): a round
        // whose every job refused still frees the ops it deferred - a
        // refusal is final, so they run next round against the world as
        // it stands.
        if attempted {
            Some(RegenerateRound(staged))
        } else {
            self.done = true;
            None
        }
    }

    /// Take a finished round's results: its generated paths join the
    /// batch, and its refusals are named in `skipped`.
    pub fn land(&mut self, round: FinishedRound) {
        self.starts.push(self.parts.len());
        for (name, result) in round.0 {
            match result {
                Ok(part) => self.parts.push(part),
                Err(err) => self.skipped.push((name, err.to_string())),
            }
        }
    }

    /// #2257: the operations of the batch, and of `round`, are still what
    /// they were when they were staged. A round that lands after an edit,
    /// an undo or a delete of one of them must not be written.
    /// #4444 S2: each landed round is checked against the world it was
    /// staged in - the earlier rounds applied, not its own parts - and only
    /// then applied; a part's inputs stamp can read a part of its own round
    /// (a carried stock across setups).
    #[must_use]
    pub fn still_current(&self, world: &World, round: &FinishedRound) -> bool {
        let mut applied = 0;
        let mut current = true;
        for (i, &start) in self.starts.iter().enumerate() {
            let end = self.starts.get(i + 1).copied().unwrap_or(self.parts.len());
            let parts = self.parts.get(start..end).unwrap_or_default();
            if !parts.iter().all(|p| p.still_current(world)) {
                current = false;
                break;
            }
            for part in parts {
                part.apply(world);
            }
            applied = end;
        }
        if current {
            current = round.0.iter().all(|(_, r)| r.as_ref().map_or(true, |p| p.still_current(world)));
        }
        for part in self.parts[..applied].iter().rev() {
            part.invert(world);
        }
        current
    }

    /// Rounds staged so far.
    #[must_use]
    pub fn rounds(&self) -> usize {
        self.rounds
    }

    /// The one undoable command. An op still Stale after the cap (a cycle
    /// no order converges) is named in `skipped`, never silent - the post
    /// refuses it anyway.
    #[must_use]
    pub fn finish(self, world: &World) -> RegenerateAll {
        let RegenerateBatch { parts, mut skipped, spared, rounds, .. } = self;
        for part in &parts {
            part.apply(world);
        }
        for (name, entity) in crate::setup::operation_order(world) {
            if operation::status_of(world, &entity) == operation::OpStatus::Stale
                && !skipped.iter().any(|(n, _)| *n == name)
                && !spared.contains(&name)
            {
                skipped.push((name, format!("still stale after {rounds} regeneration round(s)")));
            }
        }
        for part in parts.iter().rev() {
            part.invert(world);
        }
        RegenerateAll { parts, skipped }
    }
}

impl RegenerateRound {
    /// The operations this round generates, in program order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|s| s.name.as_str())
    }

    /// #6955: as [`finish`](Self::finish), with one cancel flag for the
    /// whole round and one progress sink for each operation (in the order
    /// of [`names`](Self::names)). Each parallel task installs both on its
    /// own thread. A set flag stops each running job at its next cancel
    /// point and starts no job that has not begun.
    #[must_use]
    pub fn finish_watched(
        self,
        cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
        sinks: Vec<std::sync::Arc<crate::commands::GenerationProgress>>,
    ) -> FinishedRound {
        use rayon::prelude::*;
        let sinks = &sinks;
        FinishedRound(
            self.0
                .into_par_iter()
                .enumerate()
                .map(|(ix, job)| {
                    let name = job.name.clone();
                    let sink = sinks.get(ix).cloned().unwrap_or_default();
                    (name, job.finish_watched(std::sync::Arc::clone(&cancel), sink))
                })
                .collect(),
        )
    }

    /// Run the round's generators in parallel. Reads no world.
    #[must_use]
    pub fn finish(self) -> FinishedRound {
        use rayon::prelude::*;
        FinishedRound(
            self.0
                .into_par_iter()
                .map(|job| {
                    let name = job.name.clone();
                    (name, job.finish())
                })
                .collect(),
        )
    }
}

/// One round: every Stale op not yet refused nor spared, staged in program order
/// against the world as it stands. An op that reads the program ahead
/// waits for a later round when an op ahead of it in its setup is staged
/// in this one (#153 review N1): it would be stamped against that op's
/// old path and re-run, so each op generates once and setups still run
/// side by side. The bool says whether anything was staged (or refused
/// at the stage door) this round - the loop's progress signal.
fn stage_round(world: &World, spared: &[String], skipped: &mut Vec<(String, String)>) -> (Vec<Staged>, bool) {
    let mut staged = Vec::new();
    let mut staged_setups: Vec<Option<String>> = Vec::new();
    let mut attempted = false;
    for (name, entity) in crate::setup::operation_order(world) {
        if operation::status_of(world, &entity) != operation::OpStatus::Stale
            || skipped.iter().any(|(n, _)| *n == name)
            || spared.contains(&name)
        {
            continue;
        }
        let Some(op) = model::operation_of(world, &entity) else {
            continue;
        };
        let setup = crate::setup::effective(world, op.setup.as_deref());
        if operation::reads_prior(&op.params) && staged_setups.contains(&setup) {
            continue; // its program ahead moves this round
        }
        attempted = true;
        match stage_generation(world, &name) {
            Ok(job) => {
                staged.push(job);
                staged_setups.push(setup);
            }
            Err(err) => skipped.push((name, err.to_string())),
        }
    }
    (staged, attempted)
}
