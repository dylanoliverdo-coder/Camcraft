//! The one rule of an armed pick in the view (#9162): it lives while its page
//! draws the control that armed it, for the same document and the same thing.
//! A control that is scrolled out of sight is drawn: a scroll ends no pick.
//! The collectors themselves are in `pick_collectors`.
//! Provenance: our own UI rule; no vendor material.

use crate::pick_collectors::{ALL, Collector};
use crate::state::{State, UiTarget};

/// What an armed pick was armed for: the document, the page with its thing (an
/// operation, a setup, a model), and for the picks of the setup page the setup that
/// is active. Locate has its form on two pages and names its own thing.
#[derive(Clone, Debug)]
pub(crate) struct Home {
    document: String,
    thing: Option<(UiTarget, Option<String>)>,
    /// The last frame that had its control. None when it was just armed: the
    /// control is drawn armed from the next frame on.
    seen: Option<u64>,
    /// How many lines the status had by then (`StatusText::serial`).
    said: u64,
}

impl Home {
    pub(crate) fn of(pick: Collector, state: &State) -> Self {
        let thing = match pick {
            // The page of a setup shows the active one, whatever group is open.
            Collector::WcsAnchor | Collector::WcsCircle | Collector::Axis | Collector::Plane | Collector::Wcs | Collector::Points | Collector::Cylinder | Collector::Origin | Collector::Text => {
                Some((state.pane_target(), camcraft_app::setup::active(&state.world)))
            }
            Collector::ModelAlign => Some((state.pane_target(), None)),
            Collector::TiltFace | Collector::StartExit | Collector::HolePick | Collector::SheetTabs | Collector::WireSync | Collector::Boundary => Some((state.pane_target(), None)),
            Collector::Locate | Collector::Measure => None,
        };
        Self { document: state.document_key(), thing, seen: None, said: state.status.serial() }
    }

    fn is(&self, now: &Self) -> bool {
        self.document == now.document && self.thing == now.thing
    }

    /// Why a pick of this home ends, in the words of the status line.
    fn why(&self, now: &Self) -> &'static str {
        let page = |home: &Self| home.thing.as_ref().map(|(page, _)| page.clone());
        if self.document != now.document {
            "another project is open now"
        } else if self.thing != now.thing && page(self) == page(now) {
            "another setup is active now"
        } else {
            "its page does not draw its button now"
        }
    }
}

/// Why a pick in the view cannot write to the open operation: the view, its stock and
/// its places are those of the active setup, and the operation belongs to another one.
/// Its point would be a place of the wrong setup. Measure writes nothing.
pub(crate) fn other_setup(state: &State) -> Option<String> {
    let w = &state.world;
    let name = state.open_operation()?;
    let own = camcraft_app::program_entry::effective_setup(w, &camcraft_app::model::find_by_name(w, name)?);
    let active = camcraft_app::setup::active(w);
    if own == active || crate::pick_collectors::current(state) == Some(Collector::Measure) {
        return None;
    }
    let word = |s: Option<String>| s.unwrap_or_else(|| "no setup".to_owned());
    let (own, label) = (word(own), state.op_label(name));
    Some(format!("{label} is an operation of {own}, and {} is the active setup. Make {own} active, then pick.", word(active)))
}

/// The setup to make active, when [`other_setup`] refuses the picks of the open operation.
pub(crate) fn setup_to_activate(state: &State) -> Option<String> {
    let _ = other_setup(state)?;
    let e = camcraft_app::model::find_by_name(&state.world, state.open_operation()?)?;
    camcraft_app::program_entry::effective_setup(&state.world, &e)
}

/// [`other_setup`], said on the status line. Each writer of a pick asks it first.
pub(crate) fn refused_here(state: &mut State) -> bool {
    let why = other_setup(state);
    if let Some(why) = &why {
        *state.status = format!("Nothing picked: {why}");
    }
    why.is_some()
}

/// The frame in which an armed control was drawn last, and whose it was.
fn mark_id() -> egui::Id {
    egui::Id::unique("armed-pick-drawn")
}

/// The control of `pick` says that its page draws it, armed. Each control
/// that arms a pick calls it while the pick is armed, in every frame; without
/// it the pick ends one frame after it was armed.
pub(crate) fn drawn(ui: &egui::Ui, pick: Collector) {
    let frame = ui.ctx().cumulative_frame_nr();
    ui.data_mut(|d| d.insert_temp(mark_id(), (frame, pick)));
}

/// The one rule of an armed pick: it lives while its page draws the control that
/// armed it, for the same document and the same thing. The shell asks after
/// the panes are drawn. Another page, Close, a fold, another group of the page,
/// a hidden pane and another project all take the control away or change what it
/// is for; the next click in the view would then write into a thing that the
/// user did not arm it for.
pub(crate) fn end_undrawn(ctx: &egui::Context, state: &mut State) {
    // This pass is drawn again (`request_discard`), and it can have stopped
    // before the control: the pass that counts asks.
    if ctx.will_discard() {
        return;
    }
    let Some(pick) = armed_pick(state) else {
        state.pick_home = None;
        return;
    };
    let now = Home::of(pick, state);
    let frame = ctx.cumulative_frame_nr();
    let on_screen = ctx.data(|d| d.get_temp::<(u64, Collector)>(mark_id())) == Some((frame, pick));
    let home = state.pick_home.get_or_insert_with(|| now.clone());
    // A gap is another document tab in front: this one had no frame meanwhile.
    let no_gap = home.seen.is_none_or(|last| last + 1 >= frame);
    if home.is(&now) && no_gap && (on_screen || home.seen.is_none()) {
        home.seen = Some(frame);
        home.said = state.status.serial();
        return;
    }
    end(state, (!no_gap).then_some("another project was in front"));
}

/// The pane with the controls is hidden before the view takes its clicks.
pub(crate) fn end_hidden(state: &mut State) {
    if armed_pick(state).is_some() {
        end(state, None);
    }
}

/// The first question of each click in the view: since the last frame the
/// document or the thing can be another one.
pub(crate) fn end_left(state: &mut State) {
    let Some(pick) = armed_pick(state) else { return };
    let now = Home::of(pick, state);
    if !state.pick_home.get_or_insert_with(|| now.clone()).is(&now) {
        end(state, None);
    }
}

fn armed_pick(state: &State) -> Option<Collector> {
    ALL.into_iter().find(|c| c.of_a_page() && c.armed(state))
}

/// End it, and say so. A line that came since the last frame of the pick stays:
/// it says what the user did, or what was refused.
fn end(state: &mut State, why: Option<&'static str>) {
    let home = state.pick_home.take();
    while let Some(pick) = armed_pick(state) {
        let now = Home::of(pick, state);
        pick.stop(state);
        if home.as_ref().is_none_or(|home| home.said == now.said) {
            let why = why.unwrap_or_else(|| home.as_ref().unwrap_or(&now).why(&now));
            *state.status = format!("The pick of {} ended: {why}.", pick.noun());
        }
        if pick.armed(state) {
            break;
        }
    }
    state.clear_pick_highlight();
}
