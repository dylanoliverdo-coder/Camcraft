//! The status strip's right-hand chips (#5233): units, work offset and
//! post, each read live from the document. Provenance: our own design
//! notes (UI revD slice 13). The work-offset word is the one the setup's
//! own post names (`setup::wcs_name`), so the chip and the setup tree
//! always agree.

use egui::{Frame, Margin, Response, RichText, Stroke, Ui};

use camcraft_app::{posting, setup};

use crate::egui_app::theme::Tokens;
use crate::state::State;

/// The three chip texts, left to right: units, work offset, post.
/// Read from the world each frame, so Apply, Undo and Open show at once.
#[must_use]
pub(crate) fn texts(state: &State) -> [(String, &'static str); 3] {
    let active = setup::active(&state.world);
    let post = posting::post_label(&state.world);
    [
        (state.units().suffix().to_owned(), "Units"),
        (crate::gizmo_label::offset_words(&state.world, active.as_deref()), "Work offset"),
        (post_chip(state, &post), "Post"),
    ]
}

/// The word of the experimental chip (#8179).
pub(crate) const EXPERIMENTAL: &str = "experimental";

/// The chip's hover text: what the word means and how to leave it.
const EXPERIMENTAL_TIP: &str =
    "The V2 path planner (DEBUGGING V2 PATHS) made the path of the selected operation; it is not posted";

/// "experimental" when the selected operation's path on record is a V2
/// path (#8179): the app's one test (`planner_choice::is_v2_path`), the
/// same that holds the post, so each kind that V2 plans shows it.
#[must_use]
pub(crate) fn experimental(state: &State) -> Option<&'static str> {
    let crate::state::UiTarget::Operation(name) = state.pane_target() else { return None };
    let entity = camcraft_app::model::find_by_name(&state.world, &name)?;
    camcraft_app::operation::planner_choice::is_v2_path(&state.world, &entity).then_some(EXPERIMENTAL)
}

/// The post chip before a machine or a post is chosen.
pub(crate) const NO_POST: &str = "no post yet";

/// The post that setup `ctx`'s rows name (the setup page, the Browser row):
/// [`NO_POST`] until a machine or a post is chosen, as the chip says it
/// (the walk of 22 Dec), else the post's label.
pub(crate) fn setup_post_words(world: &camcraft_app::world::World, ctx: Option<&str>) -> String {
    let (path, machine) = camcraft_app::setup_mount::machine_of(world, ctx);
    let post = camcraft_app::setup_mount::post_of(world, ctx);
    if machine.is_none() && path.is_empty() && post == camcraft_app::schema::PostRef::Builtin {
        return NO_POST.to_owned();
    }
    posting::post_ref_label(&post)
}

/// The post chip: the post's name, and (#5489) a mismatch flag when that
/// post does not serve the document's machine, so a mode switch never
/// leaves a mill post looking right on an EDM.
fn post_chip(state: &State, label: &str) -> String {
    // The walk of 22 Dec: a new document with no machine named the default
    // post as if it were chosen. Until a machine or a post is chosen, say so.
    let active = setup::active(&state.world);
    let (path, machine) = camcraft_app::setup_mount::machine_of(&state.world, active.as_deref());
    if machine.is_none() && path.is_empty() && posting::post_of(&state.world) == camcraft_app::schema::PostRef::Builtin {
        return NO_POST.to_owned();
    }
    let text = post_text(label);
    match crate::machine_modes::post_mismatch(&state.world) {
        Some((_, kind)) => format!("{text} - not for {}", kind.label()),
        None => text,
    }
}

/// The registry name, or the bare file name of a user's own post: a
/// full path never rides the strip (#2750).
fn post_text(label: &str) -> String {
    let name = label.split(" (built-in").next().unwrap_or(label);
    let tail = name.rsplit(['/', '\\']).next().unwrap_or(name);
    if tail.is_empty() { "custom post".to_owned() } else { tail.to_owned() }
}

fn chip(ui: &mut Ui, text: &str, what: &str, ink: egui::Color32) -> Response {
    Frame::new()
        .stroke(Stroke::new(1.0, ink.gamma_multiply(0.5)))
        .corner_radius(8.0)
        .inner_margin(Margin::symmetric(8, 1))
        .show(ui, |ui| ui.label(RichText::new(text).color(ink).small()))
        .response
        .on_hover_text(what)
}

/// Lay the chips out in a right-to-left strip so they read units, offset,
/// post from the left.
pub(super) fn show(ui: &mut Ui, state: &State, pal: &Tokens) {
    for (text, what) in texts(state).iter().rev() {
        chip(ui, text, what, pal.text_dim);
    }
    // #8179: left of the units chip, only while the selected path is V2.
    if let Some(word) = experimental(state) {
        chip(ui, word, EXPERIMENTAL_TIP, pal.accent);
    }
}

#[cfg(test)]
mod tests {
    use super::{post_text, texts};
    use crate::state::{CommandKind, State};
    use camcraft_app::setup;

    fn run(state: &mut State, k: CommandKind) {
        state.pending.push_back(k);
        state.drain_actions();
    }

    fn with_setup() -> State {
        let mut state = State::new();
        run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
        state
    }

    /// A zero that nobody placed is no "G54": the chip says so until it has a
    /// place, and again after an undo.
    #[test]
    fn the_offset_chip_says_that_the_zero_is_not_placed() {
        let mut state = with_setup();
        assert_eq!(texts(&state)[1].0, "G54 \u{b7} model origin (not placed)");
        place(&mut state);
        assert_eq!(texts(&state)[1].0, "G54");
        run(&mut state, CommandKind::Undo);
        assert_eq!(texts(&state)[1].0, "G54 \u{b7} model origin (not placed)");
    }

    fn place(state: &mut State) {
        run(state, CommandKind::SetWcs { pos: [0.0; 3], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    }

    /// The chip text and the setup tree's WCS word for the active setup.
    fn chip_and_tree(state: &State) -> (String, String) {
        let tree = setup::wcs_name(&state.world, setup::active(&state.world).as_deref());
        (texts(state)[1].0.clone(), tree)
    }

    #[test]
    fn the_offset_chip_equals_the_setup_tree_on_fanuc_g54() {
        let mut state = with_setup();
        place(&mut state);
        let (chip, tree) = chip_and_tree(&state);
        assert_eq!(chip, "G54");
        assert_eq!(chip, tree);
    }

    #[test]
    fn the_offset_chip_equals_the_setup_tree_on_heidenhain_preset_1() {
        let mut state = with_setup();
        place(&mut state);
        run(&mut state, CommandKind::SelectPostNamed("Heidenhain".into()));
        let (chip, tree) = chip_and_tree(&state);
        assert_eq!(chip, "preset 1");
        assert_eq!(chip, tree);
    }

    #[test]
    fn the_offset_chip_equals_the_setup_tree_on_a_named_extended_offset() {
        let mut state = with_setup();
        place(&mut state);
        run(&mut state, CommandKind::SelectPostNamed("Tormach PathPilot".into()));
        run(&mut state, CommandKind::SetSetupWorkOffset { setup: "Setup1".into(), slot: Some(9) });
        let (chip, tree) = chip_and_tree(&state);
        assert_eq!(chip, "G54.1 P10");
        assert_eq!(chip, tree);
    }

    #[test]
    fn the_post_chip_flags_a_post_that_does_not_serve_the_machine() {
        // #5489: a mill post on a wire EDM says so on the chip.
        let mut state = State::new();
        run(&mut state, CommandKind::LoadBuiltinMachine("Sodick ALC400G".into()));
        assert_eq!(texts(&state)[2].0, "Fanuc - not for wire EDM");
        run(&mut state, CommandKind::Undo);
        assert_eq!(texts(&state)[2].0, super::NO_POST, "undo: no machine, and no post chosen");
    }

    /// The walk of 22 Dec: a new document with no machine names no post;
    /// a chosen post or a machine names its post.
    #[test]
    fn the_post_chip_names_no_post_before_a_machine_or_a_post_is_chosen() {
        let mut state = State::new();
        assert_eq!(texts(&state)[2].0, super::NO_POST);
        run(&mut state, CommandKind::SelectPostNamed("Fanuc".into()));
        assert_eq!(texts(&state)[2].0, "Fanuc", "a post chosen by name is named");
        run(&mut state, CommandKind::Undo);
        run(&mut state, CommandKind::LoadBuiltinMachine("Sodick ALC400G".into()));
        assert!(texts(&state)[2].0.starts_with("Fanuc"), "a machine: its post is named");
    }

    /// The walk of 22 Dec: the setup page and the Browser row say what the
    /// chip says before a machine is chosen.
    #[test]
    fn a_setup_names_no_post_before_a_machine_or_a_post_is_chosen() {
        let mut state = State::new();
        assert_eq!(super::setup_post_words(&state.world, None), super::NO_POST);
        run(&mut state, CommandKind::SelectPostNamed("Fanuc".into()));
        assert!(super::setup_post_words(&state.world, None).starts_with("Fanuc"), "a chosen post is named");
    }

    #[test]
    fn a_post_path_shows_only_its_file_name() {
        assert_eq!(post_text("C:\\users\\me\\mine.cps"), "mine.cps");
        assert_eq!(post_text("Haas (built-in)"), "Haas");
    }
}
