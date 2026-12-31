//! What a command does while a number is typed on the operation page. The
//! second table names every command, so a new one has to say it.
//! Provenance: our own page law; no vendor material.

use super::cmd::Cmd;

impl Cmd {
    /// Whether the key of this command also fires while a number is typed on
    /// the operation page: what is saved, posted or generated is what the page
    /// shows, so the field ends first (`op_draft`).
    pub(in crate::egui_app) const fn ends_typing(self) -> bool {
        matches!(self, Cmd::New | Cmd::Project | Cmd::Save | Cmd::SaveAs | Cmd::Post | Cmd::Run | Cmd::Quit | Cmd::Simulate | Cmd::Deviate)
    }

    /// Whether the command reads the document or leaves the page: pressed
    /// while a number is typed, it waits for the field to give its number to
    /// the draft (`run::run_cmd`, one door for the ribbon, the menus and the
    /// keys). Another active setup is another page too.
    pub(in crate::egui_app) const fn reads_the_page(self) -> bool {
        match self {
            Cmd::New
            | Cmd::Project
            | Cmd::Save
            | Cmd::SaveAs
            | Cmd::Post
            | Cmd::Activate(_)
            // #7698: Setup adds a setup, so it waits for the typed number as Create does.
            | Cmd::Setups
            | Cmd::Create(_)
            | Cmd::Undo
            | Cmd::Redo
            | Cmd::Run
            | Cmd::RegenerateStale
            | Cmd::RegenerateAll
            | Cmd::Delete
            | Cmd::Simulate
            | Cmd::Deviate
            | Cmd::Copy
            | Cmd::Paste
            | Cmd::Quit => true,
            // These open a page through `actions::target`, which waits itself.
            Cmd::Stock | Cmd::Origin | Cmd::Tools => false,
            // These leave the page as it is.
            Cmd::Model
            | Cmd::More(_)
            | Cmd::Frame
            | Cmd::Paths
            | Cmd::View
            | Cmd::Theme
            | Cmd::Projection
            | Cmd::Measure
            | Cmd::Settings
            | Cmd::ApplyCutRecipe
            | Cmd::Nav(_) => false,
        }
    }
}
