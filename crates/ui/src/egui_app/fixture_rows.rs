//! One fixture in the Workholding group (#509): the item line (its name, what it
//! is, and a menu with Place, Locate part, Unmark and Delete), the place or the
//! locate form while it is open, a vise's rows (`vise_card`), where it stands, its
//! own rows (plate, accessory, profile), and "Collision check": how the check sees
//! it, and whether it turns with the part. The place form is a labelled X / Y / Z /
//! roll / pitch / yaw form, with the Model page's six quarter-turn buttons (#2174).
//! Every edit lands through the same commands as before (`MoveFixture`,
//! `SetFixtureFixed`, `UntagFixture`, `DeleteFixture`); the draft is view state,
//! never history.
//! Provenance: our own layout over our own commands; specced from the
//! contributor's hands-on report on #509, no HSMWorks material involved.

use egui::Ui;

use camcraft_app::schema::Location;
use camcraft_app::{fixture, model, units};

use crate::state::{CommandKind, FixtureUi, State, euler_deg, quat_yaw_deg};

use super::layout::{group_open, prop_row};
use super::fields::{num_plain_row, num_row};

const FIXED_HELP: &str = "On: a table or tailstock - it stands still while a rotary turns the part, \
     so it is collision-checked in the machine frame. Off: a chuck, turning with the part.";

/// The draft that opens `name`'s place form at where it stands now.
fn draft_of(name: &str, loc: &Location) -> FixtureUi {
    let [roll, pitch, yaw] = euler_deg(loc.rot);
    FixtureUi {
        name: name.to_owned(),
        x: loc.pos.x,
        y: loc.pos.y,
        z: loc.pos.z,
        roll_deg: roll,
        pitch_deg: pitch,
        yaw_deg: yaw,
        of: Some(*loc),
    }
}

/// The label of the row that says where a fixture stands.
pub(crate) const POSITION: &str = "Position";
/// The fold with what the collision check reads of a fixture.
pub(crate) const CHECK: &str = "Collision check";

/// The accessible name of the menu of fixture `name`.
#[must_use]
pub(crate) fn menu_name(name: &str) -> String {
    format!("Actions of fixture {name}")
}

/// Draw one fixture: `loc` is where it stands, `fixed` its current
/// turns-with-the-part flag (both read by the caller from the world).
pub(super) fn row(ui: &mut Ui, state: &mut State, name: &str, loc: &Location, fixed: bool) {
    let u = state.units();
    let def = model::find_by_name(&state.world, name).and_then(|e| fixture::def_of(&state.world, &e));
    // The sizes of a thing that an import put another shape over say nothing of it.
    let reshaped = model::find_by_name(&state.world, name).is_some_and(|e| camcraft_app::vise_print::reshaped(&state.world, &e));
    item_line(ui, state, name, loc, def.as_ref(), reshaped);
    super::fixture_says::answers(ui, state, name);
    if state.fixture_ui.name == name {
        if state.fixture_ui.of != Some(*loc) {
            state.fixture_ui = draft_of(name, loc);
        }
        place_form(ui, state, name);
    }
    if super::locate_form::armed_for(state, name, None) {
        super::locate_form::form(ui, state);
    }
    if let Some(d) = &def
        && let Some(p) = &d.vise
        && !reshaped
    {
        super::vise_card::rows(ui, state, name, p, d.setup.as_deref());
    }
    prop_row(ui, POSITION, |ui| ui.add(egui::Label::new(place_text(loc, u)).wrap()));
    super::fixture_plate_rows::plate_rows(ui, state, name);
    if !reshaped {
        super::fixture_accessory_rows::sizes(ui, state, name);
    }
    super::fixture_profile_rows::row(ui, state, name);
    ui.push_id(name, |ui| group_open(ui, CHECK, None, false, |ui| check(ui, state, name, fixed)));
}

/// "X 0, Y 26.86, Z -16 mm", and the turn when it has one.
fn place_text(loc: &Location, u: units::Unit) -> String {
    let len = |v: f64| {
        let t = units::len(v, u, 3);
        let t = if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_owned() } else { t };
        if t == "-0" { "0".to_owned() } else { t }
    };
    let mut text = format!("X {}, Y {}, Z {} {}", len(loc.pos.x), len(loc.pos.y), len(loc.pos.z), u.suffix());
    if euler_deg(loc.rot).iter().any(|a| a.abs() > NO_ANGLE) {
        text.push_str(&format!(", {}", angles_text(loc.rot)));
    }
    text
}

/// What a fixture is, in a few words.
fn kind_words(loc: &Location, def: Option<&camcraft_app::schema::FixtureDef>, u: units::Unit) -> String {
    let Some(d) = def else { return "Fixture".to_owned() };
    if let Some(p) = &d.vise {
        // Along X or Y of the setup; a vise at another angle says nothing of it.
        let quarter = quat_yaw_deg(loc.rot).abs() / 90.0;
        let along = match ((quarter - quarter.round()).abs() * 90.0 <= NO_ANGLE, quarter.round() as i64 % 2) {
            (true, 0) => "jaws along X, ",
            (true, _) => "jaws along Y, ",
            _ => "",
        };
        return format!("Built-in vise {}: {along}opens to {} {}", p.size, units::len(p.max_opening, u, 3), u.suffix());
    }
    match &d.accessory {
        Some(a) => format!("Built-in {}", a.label().to_lowercase()),
        None if d.plate.plate.is_some() => "Fixture plate".to_owned(),
        None => "Fixture".to_owned(),
    }
}

/// The item line: the name, what it is, and the item's menu.
fn item_line(ui: &mut Ui, state: &mut State, name: &str, loc: &Location, def: Option<&camcraft_app::schema::FixtureDef>, reshaped: bool) {
    use solidcraft_ui_kit::{Item, Menu};
    let what = if reshaped { "Imported shape".to_owned() } else { kind_words(loc, def, state.units()) };
    let mut pick = None;
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // The button first: a long name is cut, never the menu.
            let r = super::layout::kit_button(ui, true, true, "\u{b7}\u{b7}\u{b7}");
            let menu = menu_name(name);
            let r = super::fields::named(r, &menu).on_hover_text(&menu);
            let placing = if state.fixture_ui.name == name { "Close the place form" } else { "Place…" };
            let items = [
                Item::action("place", placing, ""),
                Item::action("locate", super::locate_form::label_of(state, "Locate part…", name, None), ""),
                Item::action("unmark", "Unmark", ""),
                Item::sep(),
                Item { danger: true, ..Item::action("delete", "Delete", "") },
            ];
            pick = Menu::button_items(&r, &items).map(|i| i.id);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(egui::RichText::new(name).strong()).truncate()).on_hover_text(name);
            });
        });
    });
    super::layout::note(ui, what);
    match pick.as_deref() {
        Some("place") => state.fixture_ui = if state.fixture_ui.name == name { FixtureUi::default() } else { draft_of(name, loc) },
        // #561: put the part in this fixture by mates.
        Some("locate") => super::locate_form::arm_or_stop(state, name, None),
        Some("unmark") => state.pending.push_back(CommandKind::UntagFixture(name.to_owned())),
        Some("delete") => state.queue(CommandKind::DeleteFixture(name.to_owned())),
        _ => {}
    }
}

/// #339 slice 4: how the check judges this steel (the state word only, #6185: why a
/// box is in the Issues card). And whether it turns with the part (M13.8 (2)): a
/// chuck rides the rotary, a tailstock or a table stands still and is judged in the
/// machine frame. The box edits a copy: the flag lands through `SetFixtureFixed`.
fn check(ui: &mut Ui, state: &mut State, name: &str, fixed: bool) {
    if let Some(m) = state.fixture_mesh_state(name) {
        ui.label(format!("Collision: {}", m.label()));
    }
    let mut on = fixed;
    if ui.checkbox(&mut on, "Fixed (does not turn with the part)").on_hover_text(FIXED_HELP).changed() {
        state.pending.push_back(CommandKind::SetFixtureFixed { name: name.to_owned(), fixed: on });
    }
}

/// Less than this is the rounding of an angle, degrees.
const NO_ANGLE: f64 = 5e-7;

/// `v` with one place, and with more when it needs them: a small tilt is not zero.
fn degrees(v: f64) -> String {
    let near = |p: i32| ((v * 10_f64.powi(p)).round() / 10_f64.powi(p) - v).abs() <= NO_ANGLE;
    let places = (1..=6).find(|p| near(*p)).unwrap_or(6) as usize;
    format!("{v:.places$}°")
}

/// The row's orientation text: the yaw alone for an upright fixture,
/// all three angles (the place form's) once it is tilted (#2174).
fn angles_text(rot: [f64; 4]) -> String {
    let [r, p, y] = euler_deg(rot);
    if r.abs() <= NO_ANGLE && p.abs() <= NO_ANGLE {
        format!("yaw {}", degrees(quat_yaw_deg(rot)))
    } else {
        format!("roll {}  pitch {}  yaw {}", degrees(r), degrees(p), degrees(y))
    }
}

/// The quarter-turn buttons (#2174): the Model page's six, two rows of
/// three, each one `TurnFixture` that lands at once.
const TURNS: [(&str, usize, f64); 6] =
    [("X+", 0, 90.0), ("X-", 0, -90.0), ("Y+", 1, 90.0), ("Y-", 1, -90.0), ("Z+", 2, 90.0), ("Z-", 2, -90.0)];

/// The place draft: one labelled field per axis and the Model page's
/// three angles, then Apply, which queues `MoveFixture` - the one
/// undoable way a fixture moves. The quarter-turn buttons below queue a
/// `TurnFixture` each (#2174), as the Model page's turn a model.
fn place_form(ui: &mut Ui, state: &mut State, name: &str) {
    let u = state.units();
    let d = &mut state.fixture_ui;
    prop_row(ui, "Place X", |ui| num_row(ui, u, &mut d.x));
    prop_row(ui, "Place Y", |ui| num_row(ui, u, &mut d.y));
    prop_row(ui, "Place Z", |ui| num_row(ui, u, &mut d.z));
    prop_row(ui, "Tilt about X (roll)", |ui| num_plain_row(ui, &mut d.roll_deg));
    prop_row(ui, "Tilt about Y (pitch)", |ui| num_plain_row(ui, &mut d.pitch_deg));
    prop_row(ui, "Turn about Z (yaw)", |ui| num_plain_row(ui, &mut d.yaw_deg));
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        if ui.small_button("Apply").clicked() {
            let d = &state.fixture_ui;
            state.pending.push_back(CommandKind::MoveFixture {
                name: name.to_owned(),
                pos: [d.x, d.y, d.z],
                roll_deg: d.roll_deg,
                pitch_deg: d.pitch_deg,
                yaw_deg: d.yaw_deg,
            });
        }
    });
    ui.label("Quarter-turns about world axes (apply immediately):");
    for row in [0usize, 3] {
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            for (label, axis, degrees) in &TURNS[row..row + 3] {
                if ui.small_button(format!("Turn {label}")).clicked() {
                    state.pending.push_back(CommandKind::TurnFixture { name: name.to_owned(), axis: *axis, degrees: *degrees });
                }
            }
        });
    }
}
