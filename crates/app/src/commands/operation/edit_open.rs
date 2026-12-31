//! #9636: the marks of the feeds that nobody gave (`open_feeds`) in the commands that make
//! or edit an operation.
//!
//! Provenance: our own command rule.

use flecs_ecs::prelude::World;

use super::EditOperationParams;
use crate::commands::{Command, CommandError};
use crate::model;
use crate::open_feeds::{self, OpenFeeds, pair, put};
use crate::operation::OpParams;

/// The marks before and after an edit; `None`: they stay.
pub(super) type OpenEdit = Option<(OpenFeeds, OpenFeeds)>;

impl EditOperationParams {
    /// The parameters of a rule of the document (another material): they are the stored
    /// numbers, and nobody gave them. The marks stay.
    pub(crate) fn by_rule(world: &World, name: &str, params: OpParams) -> Result<Self, CommandError> {
        let mut cmd = Self::new(world, name, params.clone())?;
        (cmd.next.params, cmd.open) = (params, None);
        Ok(cmd)
    }

    /// `params` as they are to be stored, with the marks `open`.
    pub(super) fn stored(mut self, params: &OpParams, open: OpenFeeds) -> Self {
        if let Some(feeds) = pair(params) {
            put(&mut self.next.params, feeds);
        }
        self.open = self.open.map(|(was, _)| (was, open));
        self
    }

    /// Only the feeds `given` were given with the parameters of this edit; the door edits
    /// another field, and it read the feeds that run. Each other feed keeps its stored number
    /// and its mark. An edit without this word gives both.
    #[must_use]
    pub fn giving(mut self, given: OpenFeeds) -> Self {
        let Some((was, _)) = self.open else { return self };
        if let (Some(new), Some(stored)) = (pair(&self.next.params), pair(&self.prev.params)) {
            let pick = |given: bool, open: bool, new: f64, stored: f64| if given || !open { new } else { stored };
            put(&mut self.next.params, (pick(given.feed, was.feed, new.0, stored.0), pick(given.plunge_feed, was.plunge_feed, new.1, stored.1)));
        }
        self.open = Some((was, was.without(given)));
        self
    }

    /// [`giving`](Self::giving) no feed.
    #[must_use]
    pub fn beside_the_feeds(self) -> Self {
        self.giving(OpenFeeds::default())
    }
}

/// A command that makes the operation `name`, with its marks.
pub struct WithOpenFeeds<C> {
    command: C,
    name: String,
    open: OpenFeeds,
}

impl<C: Command> WithOpenFeeds<C> {
    #[must_use]
    pub fn new(command: C, name: &str, open: OpenFeeds) -> Self {
        Self { command, name: name.to_owned(), open }
    }
}

impl<C: Command> Command for WithOpenFeeds<C> {
    fn apply(&self, world: &World) {
        self.command.apply(world);
        if let Some(e) = model::find_by_name(world, &self.name) {
            open_feeds::set(world, &e, self.open);
        }
    }

    fn invert(&self, world: &World) {
        self.command.invert(world);
    }

    fn undo_refusal(&self) -> Option<&'static str> {
        self.command.undo_refusal()
    }
}
