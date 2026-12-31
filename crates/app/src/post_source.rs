//! Where a setup's post came from (#6542): the machine named it, the user
//! picked it, or nobody chose and it is the default. A machine that names
//! its post selects it for a setup whose post the user did not pick; a hand
//! pick is never overwritten. The commands that mount a machine and the
//! commands that pick a post read and write this one record, and the MCP
//! replies and the project file show it.
//!
//! Provenance: our own design (issue #6542; the owner's decisions on #6570
//! and #6571); no vendor material.

use flecs_ecs::core::WorldGet;
use flecs_ecs::prelude::*;

use crate::commands::CommandError;
use crate::machine::{self, Machine};
use crate::posting::{aliases, post_name, post_serves, BUILTINS};

/// Which post script the document runs (M3.3 A/B), a flecs singleton
/// like `MachineDef`: setup furniture, never a browser row.
/// `Builtin` is the app's own shipped default - the first registry
/// entry, and the meaning of a project file with no post choice at
/// all; `Named` addresses a shipped registry entry by name (M3.3 B:
/// names are stable across registry growth, indices are not, so the
/// document stores the name); `File` names the user's `.cps` by path -
/// all validated when selected (the `SelectPost` constructor compiles
/// files, checks names against the registry), re-read at post time and
/// refused by name if they went missing, never silently swapped back
/// to the default.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub enum PostRef {
    #[default]
    Builtin,
    Named(String),
    File(String),
}

/// Who chose a post. `Default` is the state of a document or setup that
/// never had a choice: a machine may select its post over it.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PostSource {
    #[default]
    Default,
    /// A mounted machine named the post (`controller.post`).
    Machine,
    /// The user picked the post; a mount never replaces it.
    User,
}

impl PostSource {
    /// The word MCP shows and the project file stores.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Machine => "machine",
            Self::User => "user",
        }
    }

    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "default" => Some(Self::Default),
            "machine" => Some(Self::Machine),
            "user" => Some(Self::User),
            _ => None,
        }
    }

    /// What a file that states no source reads as: a post other than the
    /// built-in default was chosen by someone, so it is kept as a user pick
    /// (an older file posts byte for byte as before, whatever it mounts).
    #[must_use]
    pub fn inferred(post: &PostRef) -> Self {
        if *post == PostRef::Builtin { Self::Default } else { Self::User }
    }
}

/// The document's source (the singleton).
#[must_use]
pub fn document(world: &World) -> PostSource {
    world.try_get::<&PostSource>(|s| *s).unwrap_or_default()
}

/// Write the document's source. For the commands and the project reader only.
pub fn document_set(world: &World, next: PostSource) {
    world.set(next);
}

/// Back to the default post and source: a new document.
pub fn reset(world: &World) {
    crate::posting::post_set(world, &PostRef::Builtin);
    document_set(world, PostSource::Default);
}

/// The source of the post a declared setup context posts with: the setup's
/// own when it owns a post, else the document's.
#[must_use]
pub fn of_setup(world: &World, declared: Option<&str>) -> PostSource {
    let own = crate::setup::effective(world, declared)
        .and_then(|name| crate::setup::def_of(world, &name))
        .filter(|d| d.post.is_some());
    own.map_or_else(|| document(world), |d| d.post_source)
}

/// The registry post a machine names, `None` when it names none. A name
/// that is not installed, or whose post does not serve the machine's kind,
/// is refused by name: a mount must not pass a wrong post silently.
pub fn named_by(machine: Option<&Machine>) -> Result<Option<String>, CommandError> {
    let Some(m) = machine else { return Ok(None) };
    let Some(raw) = m.post.as_deref() else { return Ok(None) };
    let name = aliases::current_name(raw);
    let kind = machine::kind(Some(m));
    if !BUILTINS.iter().any(|(b, _)| *b == name) {
        return Err(CommandError::Invalid(format!(
            "machine names the post '{raw}', which is not installed (list_posts shows the installed posts)"
        )));
    }
    if !post_serves(name, kind) {
        return Err(CommandError::Invalid(format!(
            "machine names the post '{raw}', which does not serve a {}",
            kind.word()
        )));
    }
    Ok(Some(name.to_owned()))
}

/// The post and source after a mount, for the holder (the document or a
/// setup) whose post is `post` with `source`. `named` is the post the
/// mounted machine names. A user pick stays. Else a named post is selected
/// and marked `Machine`. A machine that names none leaves the post as it
/// is; a post that a machine chose before is then marked `Default`, as no
/// machine states it any more.
#[must_use]
pub fn after_mount(post: &PostRef, source: PostSource, named: Option<&str>) -> (PostRef, PostSource) {
    match (source, named) {
        (PostSource::User, _) => (post.clone(), PostSource::User),
        (_, Some(n)) if post_name(post) == Some(n) => (post.clone(), PostSource::Machine),
        (_, Some(n)) => (PostRef::Named(n.to_owned()), PostSource::Machine),
        (_, None) => (post.clone(), PostSource::Default),
    }
}

/// The reply fields of a post choice for MCP: `post_source` is
/// `default`, `machine` or `user`.
#[must_use]
pub fn view(world: &World, declared: Option<&str>) -> &'static str {
    of_setup(world, declared).word()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_user_pick_stays_a_named_post_is_taken_and_none_leaves_the_post() {
        let fanuc = PostRef::Builtin;
        let haas = PostRef::Named("Haas".into());
        assert_eq!(after_mount(&haas, PostSource::User, Some("Mach4")), (haas.clone(), PostSource::User));
        assert_eq!(
            after_mount(&fanuc, PostSource::Default, Some("Mach4")),
            (PostRef::Named("Mach4".into()), PostSource::Machine)
        );
        assert_eq!(
            after_mount(&haas, PostSource::Machine, Some("Mach4")),
            (PostRef::Named("Mach4".into()), PostSource::Machine)
        );
        assert_eq!(after_mount(&haas, PostSource::Machine, None), (haas.clone(), PostSource::Default));
        assert_eq!(after_mount(&fanuc, PostSource::Default, None), (fanuc, PostSource::Default));
    }

    #[test]
    fn the_words_round_trip_and_an_unknown_word_is_none() {
        for s in [PostSource::Default, PostSource::Machine, PostSource::User] {
            assert_eq!(PostSource::from_word(s.word()), Some(s));
        }
        assert_eq!(PostSource::from_word("auto"), None);
    }
}
