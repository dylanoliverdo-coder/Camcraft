//! Why a post wrote several files, and what each holds (#7055): one file
//! per setup (the between-setups choice) or one file per machine and post
//! (#388 mounts), with the setups, machine and post of each file.
//!
//! Provenance: our own design (issue #7055); one NC program for each setup
//! or each machine is general machine-shop practice - no vendor
//! implementation inspected.

use super::PostedMount;
use crate::schema::BetweenSetups;
use flecs_ecs::prelude::World;

/// The reason a post split the program into several files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitKind {
    /// Between setups is One file per setup: each file is one setup.
    PerSetup,
    /// The setups mount different machines or posts: each file is one
    /// machine and post (#388).
    PerMachineAndPost,
}

impl SplitKind {
    /// The words of the status line: "one per ...".
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::PerSetup => "one per setup",
            Self::PerMachineAndPost => "one per machine and post",
        }
    }

    /// The stable key of a script or MCP answer.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::PerSetup => "per_setup",
            Self::PerMachineAndPost => "per_machine_and_post",
        }
    }
}

/// The split that a multi-file post of this document makes - the same
/// reading as the post's own split (`setup_change::split`).
#[must_use]
pub fn split_kind(world: &World) -> SplitKind {
    let o = crate::setup_post_options::in_force(world);
    if !o.per_op && o.between_setups == BetweenSetups::FilePerSetup {
        SplitKind::PerSetup
    } else {
        SplitKind::PerMachineAndPost
    }
}

/// The status line of a post that wrote several files: the count, the
/// unit, the real reason of the split, each file with its setups, machine
/// and post, and which file the viewer shows.
#[must_use]
pub fn posted_files_note(kind: SplitKind, files: &[PostedMount], unit: &str) -> String {
    let name = |f: &PostedMount| f.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let names: Vec<String> = files.iter().map(|f| format!("{} = {}", name(f), f.mount.label())).collect();
    let shown = files.first().map(name).unwrap_or_default();
    format!(
        "posted {} file(s) in {unit}, {}: {} - the viewer shows {shown}; the other files are in the same folder",
        files.len(),
        kind.words(),
        names.join("; "),
    )
}
