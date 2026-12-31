//! The rows of a built-in vise: "Jaw opening", which lands when its field is left
//! (one `SetVise`), "Open to stock" while the stock asks for another opening,
//! how the part is turned with the way to its row, and "Above the jaws". A height
//! typed there raises the stock on parallels, or changes the pair that is there
//! (one `RaiseInVise`).
//!
//! The page keeps no draft: a field shows the document, and a number that it gave
//! goes to the queue in the same frame, or at the release of a drag
//! (`HoldingUi::edit`). What stands true of the hold is what the seat check finds, read
//! once for each change of the document (`vise_facts`).
//! Provenance: our own rows over this repo's vise and parallels fit; holding a part
//! in a vise on parallels is public shop practice.

use egui::{Rect, Ui};

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::vise_raise::RaiseInVise;
use camcraft_app::seat_check::facts::{On, Stock, ViseFact};
use camcraft_app::units;
use camcraft_app::vise::ViseParams;

use super::layout::{button, note, prop_row};
use super::vise_facts;
use crate::state::{CommandKind, HoldingCmd, HoldingEdit, HoldingField, State};

/// The rows' labels.
pub(crate) const JAW_OPENING: &str = "Jaw opening";
pub(crate) const PART_TURNED: &str = "Part turned";
pub(crate) const ABOVE: &str = "Above the jaws";
/// The word that starts the line of the grip, above the buttons of the group.
pub(crate) const GRIPS: &str = "Grips";
/// The quiet words inside the fields: what nobody typed, and where the stock lies.
pub(crate) const AUTOMATIC: &str = "automatic";
pub(crate) const ON_FLOOR: &str = "on the floor";
/// The parallels in a vise that has no good word on its hold.
pub(crate) const PARALLELS: &str = "Parallels in it";
/// The line in place of the good words.
pub(crate) const NOT_JUDGED: &str = "The hold is not judged";
/// The button that opens or closes the jaws to the stock.
pub(crate) const CLOSE: &str = "Open to stock";

/// The rows of vise `name` (figures `p`) in `setup`, and under them what the last
/// step did to it.
pub(super) fn rows(ui: &mut Ui, state: &mut State, name: &str, p: &ViseParams, setup: Option<&str>) {
    numbers(ui, state, name, p, setup);
    if let Some(said) = state.holding_said(name) {
        note(ui, format!("Last step: {said}."));
    }
}

fn numbers(ui: &mut Ui, state: &mut State, name: &str, p: &ViseParams, setup: Option<&str>) {
    let u = state.units();
    let len = |v: f64| format!("{} {}", units::len(v, u, 3), u.suffix());
    let fact = vise_facts::of(state, name, setup);
    // The good words: only where the seat check has nothing against this vise.
    let seat = fact.as_ref().and_then(|f| f.sound());
    let wide = fact.as_ref().and_then(|f| f.wide).filter(|w| (w - p.opening).abs() > vise_facts::SAME);
    let closed = seat.is_some() && wide.is_none();
    let quiet = closed.then_some((AUTOMATIC, "Closed on the stock."));
    field(ui, state, name, setup, JAW_OPENING, HoldingField::Opening, p.opening, quiet);
    if let Some(wide) = wide {
        note(ui, format!("The stock is {} wide between the jaws.", len(wide)));
        // "Put the part in the vise" closes the jaws too: one way out at a time.
        if !super::fixture_says::held(state, name) && button(ui, CLOSE).on_hover_text("Move the jaws against the stock, as the vise stands").clicked() {
            state.pending.push_back(CommandKind::SetVise { name: name.to_owned(), params: p.clone(), from_stock: true });
        }
    }
    if let Some(s) = setup.map(str::to_owned).or_else(|| camcraft_app::setup::active(&state.world)) {
        let words = super::setup_home::part_turn::words(state, &s);
        let go = prop_row(ui, PART_TURNED, |ui| {
            ui.horizontal(|ui| {
                ui.label(words);
                let link = ui.link("Stock \u{203a}").on_hover_text("Open the Stock group, where the part is turned");
                super::fields::named(link, "Stock").clicked()
            })
            .inner
        });
        if go {
            // The row that is marked in the Browser is the one that Delete acts on.
            super::browser_pane::open_stock(state, &s);
        }
    }
    let Some(above) = fact.as_ref().and_then(|f| f.above) else { return };
    if p.seat_height() > 0.0 {
        // The stock lies on the step of the jaws: no pair goes under it.
        prop_row(ui, ABOVE, |ui| ui.label(len(above)));
    } else {
        let floor = seat.is_some_and(|s| matches!(s.on, On::Floor));
        field(ui, state, name, setup, ABOVE, HoldingField::Above, above, floor.then_some((ON_FLOOR, "On the vise floor. A height typed here raises the stock on parallels.")));
        table_note(ui, state, name, p, setup, above);
    }
    let Some(seat) = seat else {
        if let Some(fact) = fact.as_ref() {
            unsaid(ui, state, fact);
        }
        return;
    };
    let words = match &seat.on {
        // The quiet word in the field says it ("on the floor").
        On::Floor => return,
        On::Step => "On the step of the jaws.".to_owned(),
        On::Steel { names, height } if one_pair(state, names) => format!("On parallels of {}.", len(*height)),
        On::Steel { names, height } => format!("On {} of {}.", names.join(", "), len(*height)),
        On::Hangs => "Nothing under the stock: it hangs in the jaws by your word.".to_owned(),
    };
    note(ui, words);
}

/// At the height field: the vise ends below the machine table, or a height that is typed
/// here takes it there. The words are those of the parallels dialog, which does the same.
fn table_note(ui: &mut Ui, state: &State, name: &str, p: &ViseParams, setup: Option<&str>, above: f64) {
    let Some(table) = camcraft_app::fixture::table_box(&state.world, setup) else { return };
    let Some(e) = camcraft_app::model::find_by_name(&state.world, name) else { return };
    let Some(b) = camcraft_app::model::entity_world_aabb(&state.world, &e) else { return };
    let room = b.min.z - table.max.z;
    let mine = |h: &&HoldingEdit| h.vise == name && h.field == HoldingField::Above;
    let asked = state.holding.edit.as_ref().filter(mine).map_or(0.0, |h| h.value - above);
    let below = camcraft_app::fixture::below_the_table(&state.world, setup).into_iter().find(|(n, _)| n == name);
    let u = state.units();
    if let Some((_, by)) = below {
        note(ui, format!("The vise ends below the table by {} {}.", units::len(by, u, 3), u.suffix()));
    }
    // Any height that lifts the stock more than there is room under the vise.
    if room < p.jaw_height || asked > room {
        note(ui, super::fixture_accessory_dialog::FIT_SINKS_HINT);
    }
}

/// A vise with no good word on its hold keeps the number of the parallels in it. And one
/// line says why there is no word, where the seat check has none of its own.
fn unsaid(ui: &mut Ui, state: &State, fact: &ViseFact) {
    let u = state.units();
    let high = |n: &String| {
        let e = camcraft_app::model::find_by_name(&state.world, n).filter(|e| camcraft_app::vise_print::built_in(&state.world, e))?;
        match camcraft_app::fixture::def_of(&state.world, &e)?.accessory? {
            Accessory::Parallels { height, .. } => Some(height),
            _ => None,
        }
    };
    for height in fact.steel.iter().filter_map(high) {
        prop_row(ui, PARALLELS, |ui| ui.label(format!("{} {} high", units::len(height, u, 3), u.suffix())));
    }
    if !fact.found.is_empty() {
        return;
    }
    let why = match &fact.stock {
        Stock::From { setup, cut: true } => format!("this stock was cut in {setup}"),
        Stock::From { setup, cut: false } => format!("this stock comes from {setup}"),
        Stock::Other => "the stock is not a plain box".to_owned(),
        Stock::Unknown => "the stock is not known".to_owned(),
        Stock::Box if !fact.sunk.is_empty() => format!("{} stands in a jaw or in the bed of the vise", fact.sunk.join(", ")),
        Stock::Box if fact.on_edges => "a jaw meets an edge of the stock and no flat face".to_owned(),
        Stock::Box if fact.placed => "a jaw does not touch the stock, or nothing carries it".to_owned(),
        Stock::Box => "you placed this vise, or changed something in it".to_owned(),
    };
    note(ui, format!("{NOT_JUDGED}: {why}."));
}

/// "on parallels of 16.000 mm (it lay on the vise floor)": on what the stock lies after a
/// raise and lay before it. The seat check says it, or nobody.
pub(crate) fn raised_words(state: &State, raise: &RaiseInVise) -> String {
    let u = state.units();
    let len = |v: f64| format!("{} {}", units::len(v, u, 3), u.suffix());
    // The new pair is not in the document yet.
    let pair = |names: &[String], height: f64| one_pair(state, names) || (names.len() == 1 && raise.height() == Some(height));
    let on = |on: &On| match on {
        On::Floor => "on the vise floor".to_owned(),
        On::Step => "on the step of the jaws".to_owned(),
        On::Steel { names, height } if pair(names, *height) => format!("on parallels of {}", len(*height)),
        On::Steel { names, height } => format!("on {} of {}", names.join(", "), len(*height)),
        On::Hangs => "with nothing under it, by your word".to_owned(),
    };
    let now = match (raise.now(), raise.height()) {
        (Some(now), _) => on(now),
        (None, Some(high)) => format!("with parallels of {} in the vise", len(high)),
        (None, None) => "with no parallels in the vise".to_owned(),
    };
    raise.was().map_or(now.clone(), |was| format!("{now} (it lay {})", on(was)))
}

/// What the step of the seat check did to fixture `name`, read after it. A built-in vise is
/// "seated" only where the check then has the stock in it and nothing against it.
pub(crate) fn seated_words(state: &State, name: &str, setup: Option<&str>) -> &'static str {
    match vise_facts::of(state, name, setup) {
        Some(f) if f.seat.is_none() || f.held().is_some() || !f.sunk.is_empty() || f.on_edges => "moved to the stock",
        _ => "seated on the stock",
    }
}

/// Is a pair of parallels all that carries the stock?
fn one_pair(state: &State, names: &[String]) -> bool {
    let def = |n: &String| camcraft_app::model::find_by_name(&state.world, n).and_then(|e| camcraft_app::fixture::def_of(&state.world, &e));
    matches!(names, [one] if matches!(def(one).and_then(|d| d.accessory), Some(Accessory::Parallels { .. })))
}

/// One number of the vise: it shows the document, or the number of a drag.
#[allow(clippy::too_many_arguments)]
fn field(ui: &mut Ui, state: &mut State, vise: &str, setup: Option<&str>, label: &str, what: HoldingField, live: f64, quiet: Option<(&str, &str)>) {
    let mine = |e: &&HoldingEdit| e.vise == vise && e.field == what;
    let shown = state.holding.edit.as_ref().filter(mine).map_or(live, |e| e.value);
    let mut v = shown;
    let u = state.units();
    let rect = prop_row(ui, label, |ui| super::fields::num_rect(ui, u, &mut v));
    if let Some((word, hover)) = quiet {
        quiet_word(ui, rect, word, hover);
    }
    // The field writes its value only when the user edited it.
    if v.to_bits() != shown.to_bits() {
        state.holding.edit = Some(HoldingEdit { vise: vise.to_owned(), setup: setup.map(str::to_owned), field: what, value: v });
    }
}

/// A quiet word at the right end of a field, in place of a grey line under it. It is
/// drawn only where the field has room beside its number.
fn quiet_word(ui: &mut Ui, field: Rect, word: &str, hover: &str) {
    if field.width() < 110.0 {
        return;
    }
    let room = Rect::from_min_max(egui::pos2(field.right() - 100.0, field.top()), egui::pos2(field.right() - 6.0, field.bottom()));
    let text = egui::RichText::new(word).small().color(ui.visuals().weak_text_color());
    let label = egui::Label::new(text).selectable(false).sense(egui::Sense::hover());
    let layout = egui::Layout::right_to_left(egui::Align::Center);
    ui.scope_builder(egui::UiBuilder::new().max_rect(room).layout(layout), |ui| ui.add(label).on_hover_text(hover));
}

/// The lines of the grip, above the way to add more: for each built-in vise with a sound hold
/// (in the order of the cards), how much of the stock the jaws hold, and when the top of the
/// stock lies below the top of the jaws, what to type. With more than one vise each line
/// starts with the name of its vise.
pub(super) fn grip_line(ui: &mut Ui, state: &State, setup: Option<&str>) {
    let vises: Vec<String> = camcraft_app::fixture::tagged(&state.world, setup)
        .into_iter()
        .filter(|(_, e)| camcraft_app::fixture::def_of(&state.world, e).is_some_and(|d| d.vise.is_some()))
        .map(|(n, _)| n)
        .collect();
    // `tagged` is the order of the cards: the page sorts the vises first and keeps this order.
    let many = vises.len() > 1;
    let u = state.units();
    let len = |v: f64| format!("{} {}", units::len(v, u, 3), u.suffix());
    for name in vises {
        let Some(fact) = vise_facts::of(state, &name, setup) else { continue };
        let Some(seat) = fact.sound() else { continue };
        let (lead, grips) = if many { (format!("{name}: "), "grips") } else { (String::new(), GRIPS) };
        let line = match fact.above.filter(|a| *a < -vise_facts::SAME) {
            Some(below) => format!("{lead}{grips} {} of stock, but its top lies {} below the top of the jaws. Type a height above the jaws to raise it.", len(seat.grip), len(-below)),
            None => format!("{lead}{grips} {} of stock.", len(seat.grip)),
        };
        note(ui, line);
    }
}

/// Queue the number that the page gave, once no pointer is pressed on the page: a
/// drag is one undo step. Runs on each frame, also when another page opens.
pub(super) fn settle(ui: &Ui, state: &mut State, page: Rect) {
    let held = ui.input(|i| i.pointer.any_down() && i.pointer.press_origin().is_some_and(|p| page.contains(p)));
    if held {
        return;
    }
    let Some(e) = state.holding.edit.take() else { return };
    let command = match e.field {
        HoldingField::Above => CommandKind::Holding(HoldingCmd::Raise { setup: e.setup, vise: e.vise, above: e.value }),
        HoldingField::Opening => {
            let of = |s: &State| camcraft_app::model::find_by_name(&s.world, &e.vise).and_then(|v| camcraft_app::fixture::def_of(&s.world, &v))?.vise;
            let Some(p) = of(state) else { return };
            CommandKind::SetVise { name: e.vise.clone(), params: p.with_opening(e.value), from_stock: false }
        }
    };
    // Before what the frame queued: a switch of the setup or the document runs after.
    state.pending.push_front(command);
}

#[cfg(test)]
#[path = "vise_card_tests.rs"]
mod tests;
