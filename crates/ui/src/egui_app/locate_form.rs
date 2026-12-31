//! The locate-in-fixture tools (#561), drawn on the Fixtures page (a
//! "Locate part…" verb per fixture row) and on the Model page (a part's
//! "Locate in fixture" row, a fixture's "Locate part…"): pick a part face
//! or point, then the fixture face or point it sits on - one to three
//! mates (floor, jaw, stop) - choose which body moves, nudge X / Y / Z
//! and turn, Apply. The picks are view state (`crate::locate_pick`);
//! Apply queues `CommandKind::Locate`, one undoable `Locate`. The app
//! says whether the mates solve and, if not, why - on the disabled
//! Apply, in the Next hint (which offers Apply only when it would land)
//! and on a line of its own. Mates read in plain words in the setup frame
//! (`locate_pick::describe`: a face by its outward normal, a point by
//! its coordinates); the offset names its frame and the turn its mate and
//! sense.
//!
//! Provenance: our own UI over 3-2-1 fixturing practice; no vendor
//! material consulted.

use egui::{Label, RichText, Ui};

use camcraft_app::fixture_locate::{LocateBody, Mover};

use crate::locate_pick::{self, LocateDraft};
use crate::state::{CommandKind, State};

use super::fields::{num, num_plain};
use super::layout::{Look, Seg, choice_line, kit_segments, prop_row};

const PLACE_BY_HINT: &str = "Stock faces: pick faces of the stock. The part moves and the stock follows it, so the part keeps its place in the stock. Part faces: pick faces of the part itself.";
const MOVER_HINT: &str = "Move the part: the part (and the stock that follows it) goes into the fixture. Move the fixture: the fixture comes to the part; the part keeps its place.";

/// The verb that arms (or stops) the mate picks for `fixture`; `part`
/// when the page already knows the part.
pub(super) fn arm_button(ui: &mut Ui, state: &mut State, label: &str, fixture: &str, part: Option<&str>) {
    let armed = armed_for(state, fixture, part);
    if super::pick_button::pick_button(ui, armed, if armed { "Stop locating" } else { label })
        .on_hover_text("Pick a part face or point, then the fixture face or point it sits on - up to three mates.")
        .clicked()
    {
        arm_or_stop(state, fixture, part);
    }
}

/// What the item menu says of the verb: `label`, or how to stop it.
pub(super) fn label_of<'a>(state: &State, label: &'a str, fixture: &str, part: Option<&str>) -> &'a str {
    if armed_for(state, fixture, part) { "Stop locating" } else { label }
}

/// The verb of the item menu: arm the draft for `fixture`, or stop it when it is
/// armed.
pub(super) fn arm_or_stop(state: &mut State, fixture: &str, part: Option<&str>) {
    if armed_for(state, fixture, part) {
        locate_pick::disarm(state);
    } else {
        locate_pick::arm(state, fixture, part);
    }
}

/// Is the draft collecting for this fixture (and this part, when given)?
pub(super) fn armed_for(state: &State, fixture: &str, part: Option<&str>) -> bool {
    state
        .locate_pick
        .as_ref()
        .is_some_and(|d| d.fixture == fixture && part.is_none_or(|p| d.part.is_empty() || d.part == p))
}

/// The armed draft's form: the mates, which body moves, the nudge, Apply.
pub(super) fn form(ui: &mut Ui, state: &mut State) {
    let Some(d) = state.locate_pick.clone() else { return };
    state.locate_form_drawn = true;
    crate::pick_home::drawn(ui, crate::pick_collectors::Collector::Locate);
    let u = state.units();
    let part = if d.part.is_empty() { "the part" } else { &d.part };
    let title = match d.body {
        LocateBody::Part => format!("Locate {part} in {}", d.fixture),
        LocateBody::Stock => format!("Locate the stock of {part} in {}", d.fixture),
    };
    ui.label(RichText::new(title).strong());
    // The first line says what to pick.
    let none = d.mates.is_empty() && d.half.is_none();
    let what = if d.body == LocateBody::Stock { "the stock" } else { "the part" };
    if none {
        ui.add(Label::new(format!("Pick a face of {what} in the view, then the face of {} it sits on.", d.fixture)).wrap());
    }
    // #2173: which body the first pick of each mate is on. A vise holds
    // the stock, so the stock is the default when the setup has one.
    let mut body = d.body;
    choice_line(ui, true, |ui| {
        ui.label("Place by").on_hover_text(PLACE_BY_HINT);
        let opts = [Seg::new(LocateBody::Stock, "Stock faces"), Seg::new(LocateBody::Part, "Part faces")];
        kit_segments(ui, "Place by", &mut body, &opts, Look::Inline);
    });
    if body != d.body {
        locate_pick::set_body(state, body);
        return;
    }
    for (i, m) in d.mates.iter().enumerate() {
        let (p, f) = (locate_pick::describe(state, &d.fixture, &m.part), locate_pick::describe(state, &d.fixture, &m.fixture));
        ui.add(Label::new(format!("  Mate {}: {p} on {f}", i + 1)).wrap());
    }
    if let Some(h) = &d.half {
        ui.add(Label::new(format!("  Mate {}: {} on …", d.mates.len() + 1, locate_pick::describe(state, &d.fixture, h))).wrap());
    }
    let mut mover = d.mover;
    let mut off = d.offset;
    // The solve the command will run on the draft as it stands this
    // frame: a refused one greys Apply out, and the hint and the line
    // under Apply say why instead of offering Apply.
    let check = locate_pick::check(state, &d);
    ui.add(Label::new(RichText::new(format!("  Next: {}", locate_pick::next_hint(&d, &check))).weak()).wrap());
    // The fields wait for the first mate, as Apply does.
    if !none {
        mover_and_offset(ui, u, &d, &mut mover, &mut off);
    }
    if let Some(live) = state.locate_pick.as_mut() {
        live.mover = mover;
        live.offset = off;
    }
    let edited = mover != d.mover || off != d.offset;
    let draft = LocateDraft { mover, offset: off, ..d };
    // An edit this frame is judged at once, not a frame late.
    let check = if edited { locate_pick::check(state, &draft) } else { check };
    ui.horizontal_wrapped(|ui| {
        ui.add_space(12.0);
        let tip = match &check {
            Ok(()) => "Move it there - one undo step.".to_owned(),
            Err(why) => why.clone(),
        };
        if ui
            .add_enabled(check.is_ok(), egui::Button::new("Apply locate"))
            .on_hover_text(&tip)
            .on_disabled_hover_text(&tip)
            .clicked()
        {
            state.pending.push_back(CommandKind::Locate { spec: draft.spec(), mover });
        }
        if ui.small_button("Remove last").clicked() {
            locate_pick::remove_last(state);
        }
    });
    if locate_pick::is_located(&draft, &check) {
        ui.add(Label::new(RichText::new("  Located. Edit Offset or Turn to adjust, then Apply locate again.").weak()).wrap());
    } else if none {
        ui.add(Label::new(format!("  Apply waits for the first mate: a face of {what}, then the {} face it sits on.", draft.fixture)).wrap());
    } else if let Err(why) = &check {
        ui.add(Label::new(format!("  Apply waits for: {why}")).wrap());
    }
}

/// Which body moves, and the nudge.
fn mover_and_offset(ui: &mut Ui, u: camcraft_app::units::Unit, d: &LocateDraft, mover: &mut Mover, off: &mut camcraft_app::fixture_locate::LocateOffset) {
    choice_line(ui, true, |ui| {
        ui.label("Who moves").on_hover_text(MOVER_HINT);
        let opts = [Seg::new(Mover::Part, "Move the part"), Seg::new(Mover::Fixture, "Move the fixture")];
        kit_segments(ui, "Move", mover, &opts, Look::Inline);
    });
    ui.add(Label::new(RichText::new("Offset (setup X / Y / Z), part relative to the fixture:").weak()).wrap());
    prop_row(ui, "Offset X", |ui| num(ui, u, &mut off.dx));
    prop_row(ui, "Offset Y", |ui| num(ui, u, &mut off.dy));
    prop_row(ui, "Offset Z", |ui| num(ui, u, &mut off.dz));
    let about = match locate_pick::turn_mate(d) {
        Some(k) => format!("Turn about mate {k} normal (+ = counter-clockwise looking down the normal):"),
        None => "Turn about setup +Z (+ = counter-clockwise looking down from above):".to_owned(),
    };
    ui.add(Label::new(RichText::new(about).weak()).wrap());
    prop_row(ui, "Turn (deg)", |ui| num_plain(ui, &mut off.turn_deg));
}

/// The Model page's row: a part picks its fixture, a fixture locates the
/// part into itself.
pub(super) fn model_row(ui: &mut Ui, state: &mut State, name: &str) {
    let Some(e) = camcraft_app::model::find_by_name(&state.world, name) else { return };
    let is_fixture = camcraft_app::model::is_fixture(&state.world, &e);
    ui.add_space(6.0);
    ui.label("Locate in a fixture");
    if is_fixture {
        ui.horizontal_wrapped(|ui| arm_button(ui, state, "Locate part…", name, None));
        if armed_for(state, name, None) {
            form(ui, state);
        }
        return;
    }
    if !camcraft_app::setup_align::is_part(&state.world, &e) {
        return;
    }
    let fixtures: Vec<String> = camcraft_app::model::model_entities(&state.world)
        .into_iter()
        .filter(|(_, f)| camcraft_app::model::is_fixture(&state.world, f))
        .map(|(n, _)| n)
        .collect();
    if fixtures.is_empty() {
        ui.label(RichText::new("  No fixture yet - import one on a setup's Fixtures page.").weak());
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for f in &fixtures {
            arm_button(ui, state, &format!("Locate in {f}…"), f, Some(name));
        }
    });
    if fixtures.iter().any(|f| armed_for(state, f, Some(name))) {
        form(ui, state);
    }
}
