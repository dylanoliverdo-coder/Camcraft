//! The spindle speed of an operation: one field on every page. It shows the speed that the program commands: that
//! of its tool for the material of the stock, "(tool)", or the operation's own. A number that is typed there is
//! this operation's own and never writes the tool, which other operations use too; "Clear" takes it away again.
//! The field takes rpm, or the cutting (surface) speed: m/min in a millimetre document, SFM in an inch one; the
//! button with the unit behind it changes that, and so does its menu. The surface speed stands under it.
//!
//! Two kinds have no field: a turning operation at constant surface speed (G96), until it is switched to a fixed
//! speed, and a tapping cycle, whose feed is its pitch at the speed of the tool. A turning operation keeps its
//! feed per revolution when its speed changes, because the post writes that one.
//!
//! Provenance: the handbook relation Vc = pi D n (machine-tool handbooks; `camcraft_tools::cutting` uses the same).

use egui::Ui;

use camcraft_app::operation::{Family, OpParams};
use camcraft_app::schema::Operation;
use camcraft_app::tools::Tool;
use camcraft_app::units::{self, Unit};
use camcraft_app::{cutting, cutting_rows, cutting_turn, machine, model, posting, setup_workholding, stock_material, tool_cutting};

use super::layout::{self, button, list_row, list_row_wrapped, prop_row, prop_row_hint};
use crate::state::State;

/// The label of the field.
const SPINDLE: &str = "Spindle speed";
/// The items of the menu of the field.
pub(crate) const SHOW_VC: &str = "Show surface speed";
pub(crate) const SHOW_RPM: &str = "Show rpm";
/// The button that ends the constant surface speed of a turning operation.
pub(crate) const FIXED: &str = "Use fixed rpm";

/// The cutting speed of `rpm` on a cutter of diameter `d_mm`: m/min in a
/// millimetre document, SFM (surface feet per minute) in an inch one.
pub(super) fn surface_speed(rpm: f64, d_mm: f64, u: Unit) -> f64 {
    let m_per_min = camcraft_app::tool_cutting_inverse::surface_speed(d_mm, rpm);
    units::cutting_speed_to_display(m_per_min, u)
}

/// The rpm that gives cutting speed `vc` ([`surface_speed`]'s unit) on a
/// cutter of diameter `d_mm`; `None` for a diameter or speed that names no
/// spindle speed (zero, negative, non-finite).
pub(super) fn rpm_for(vc: f64, d_mm: f64, u: Unit) -> Option<f64> {
    if !(vc.is_finite() && vc > 0.0 && d_mm.is_finite() && d_mm > 0.0) {
        return None;
    }
    let m_per_min = units::cutting_speed_from_display(vc, u);
    let rpm = tool_cutting::rpm_for(m_per_min, d_mm);
    rpm.is_finite().then_some(rpm)
}

/// Why a committed value `v` set no speed, for the status line, or
/// `None` when it did (or was simply the tool's speed already). In
/// surface mode a zero / non-finite diameter is the cause, not the speed.
pub(super) fn refusal(rpm: Option<f64>, as_vc: bool, d_mm: f64) -> Option<&'static str> {
    if as_vc && !(d_mm.is_finite() && d_mm > 0.0) {
        return Some("spindle speed not changed: tool diameter must be above zero to show or set surface speed");
    }
    match rpm {
        Some(r) if r.is_finite() && r > 0.0 => None,
        _ => Some("spindle speed not changed: it must be above zero"),
    }
}

/// `rpm` held to the machine's stated `spindle_max`, with the note to show
/// when it was held (the same hold `cutting::compute` applies to a
/// suggestion; the machine check refuses an over-limit speed regardless).
pub(super) fn hold_to_machine(rpm: f64, spindle_max: Option<f64>) -> (f64, Option<String>) {
    match spindle_max {
        Some(hi) if hi.is_finite() && hi > 0.0 && rpm > hi => {
            (hi.floor(), Some(format!("spindle speed {rpm:.0} rpm held to the machine's maximum {hi:.0}")))
        }
        _ => (rpm, None),
    }
}

fn vc_unit(u: Unit) -> &'static str {
    match u {
        Unit::Millimeters => "m/min",
        Unit::Inches => "SFM",
    }
}

/// The highest speed that the machine of `op` states.
fn machine_max(state: &State, op: &Operation) -> Option<f64> {
    machine::of_setup(&state.world, op.setup.as_deref()).1.and_then(|m| m.spindle_max)
}

/// That speed, as the last words of a help text.
fn most(max: Option<f64>) -> String {
    max.map_or_else(String::new, |hi| format!(" The machine turns {hi:.0} rpm at most."))
}

fn turns(op: &Operation) -> bool {
    op.params.kind().info().family() == Family::Turn
}

/// The diameter that the surface speed is read at: a lathe turns the work, so it is the swing of the stock and
/// not the size of the insert. `None`: not known.
fn speed_diameter(state: &State, op: &Operation, tool: &Tool) -> Option<f64> {
    let d = if turns(op) { state.frame_cache.turning_diameter.read(&state.world, op.setup.as_deref()) } else { Some(tool.diameter) };
    d.filter(|d| d.is_finite() && *d > 0.0)
}

/// The rows of the speed of the operation `name`: `op`, as the page shows it, with its tool.
pub(super) fn rows(ui: &mut Ui, state: &mut State, name: &str, op: &Operation, tool: &Tool) {
    if !posting::spins_spindle(tool.kind) {
        return;
    }
    if posting::feed_depends_on_spindle(&op.params, Some(tool.kind)) {
        tap_rows(ui, state, op, tool);
    } else if !surface_rows(ui, state, name, op, tool) {
        field_row(ui, state, name, op, tool);
    }
    // The limits of the machine, the tool and the chuck are facts of the job: in view.
    for note in cutting::spindle_override_notes(&state.world, op, tool) {
        layout::consequence_wide(ui, &note);
    }
}

/// "Surface speed", under the speed that it follows from.
fn vc_row(ui: &mut Ui, rpm: f64, d: Option<f64>, turns: bool, u: Unit) {
    let at = if turns { "the largest diameter that turns" } else { "the diameter of the tool" };
    let help = format!("How fast the cutting edge moves over the material (Vc): the spindle speed of this operation at {at}. It is read only, and changes with the speed.");
    let words = d.map_or_else(|| "not stated".to_owned(), |d| format!("{:.0} {}", surface_speed(rpm, d, u), vc_unit(u)));
    prop_row_hint(ui, "Surface speed", &help, |ui| list_row(ui, words));
}

/// A tap feeds at its pitch times the speed of the tool, which is set on the tool.
fn tap_rows(ui: &mut Ui, state: &mut State, op: &Operation, tool: &Tool) {
    let rpm = cutting_rows::rpm_in(&state.world, op.setup.as_deref(), tool);
    let max = machine_max(state, op);
    let help = format!("A tap feeds at its pitch, so it runs the speed of its tool '{}'. Change it in the tool library: each operation on that tool runs the new speed.{}", op.tool, most(max));
    let open = prop_row_hint(ui, SPINDLE, &help, |ui| {
        list_row(ui, format!("{rpm:.0} rpm"));
        layout::small_button(ui, "Open the tool").on_hover_text("the speed of a tap is set in the tool library").clicked()
    });
    if open {
        super::tool_library_dialog::leave::open_tool(state, &op.tool);
    }
    vc_row(ui, rpm, speed_diameter(state, op, tool), false, state.units());
    if let Some(hi) = max.filter(|hi| rpm > *hi) {
        layout::consequence_wide(ui, &format!("the tap runs {rpm:.0} rpm, above the machine's maximum {hi:.0}"));
    }
    if let Some(own) = op.spindle_rpm {
        layout::consequence_wide(ui, &format!("a tap takes no speed of its own: this operation has {own:.0} rpm"));
        if prop_row(ui, "", |ui| button(ui, "Clear").on_hover_text("take the speed of this operation away: the tap runs the speed of its tool").clicked()) {
            state.op_ui.spindle_rpm = None;
        }
    }
}

/// The constant surface speed of a turning operation, as the lathe post writes it (G96, with the lowest of the
/// ceilings of the tool, the chuck and the machine). Only the button chooses a fixed speed, at the swing of the
/// work. False: the operation runs a fixed speed.
fn surface_rows(ui: &mut Ui, state: &mut State, name: &str, op: &Operation, tool: &Tool) -> bool {
    let setup = op.setup.as_deref();
    let css = setup_workholding::css_of(&state.world, setup, cutting_turn::css_of(&op.params, tool));
    let Some(css) = css.filter(|_| op.spindle_rpm.is_none()) else { return false };
    let max = machine_max(state, op);
    let cap = [css.max_rpm, max].into_iter().flatten().filter(|r| r.is_finite() && *r > 0.0).reduce(f64::min);
    let u = state.units();
    let limit = cap.map_or_else(|| "no rpm limit".to_owned(), |r| format!("max {r:.0} rpm"));
    let words = format!("G96 S{:.0} {} \u{b7} {limit}", units::cutting_speed_to_display(css.vc, u), vc_unit(u));
    let help = format!("The surface speed that the tool '{}' states: the spindle turns faster at a smaller diameter. It is set in the tool library.{}", op.tool, most(max));
    prop_row_hint(ui, SPINDLE, &help, |ui| list_row_wrapped(ui, words));
    let help = "one speed at each diameter (G97), for this operation only: it starts from the speed at the largest diameter that turns, and the feed per revolution stays";
    if prop_row(ui, "", |ui| button(ui, FIXED).on_hover_text(help).clicked()) {
        // Without a stock the speed that the tool states is the one to start from.
        let of_tool = cutting_rows::rpm_in(&state.world, setup, tool);
        let at = speed_diameter(state, op, tool).and_then(|d| rpm_for(css.vc, d, Unit::Millimeters));
        let (rpm, _) = hold_to_machine(at.unwrap_or(of_tool).floor(), cap);
        if let Some(why) = refusal(Some(rpm), false, 0.0) {
            *state.status = why.to_owned();
        } else {
            if put(state, name, op, tool, Some(rpm)) {
                state.spindle_as_vc = false;
            }
        }
    }
    true
}

/// The feeds of a turning operation that the program writes per revolution. The cutting feed of a thread is its
/// lead, whatever the speed.
fn per_rev_feeds(params: &mut OpParams) -> Vec<&mut f64> {
    match params {
        OpParams::Threading { plunge_feed, .. } => vec![plunge_feed],
        other => cutting_turn::turn_feeds_mut(other).map_or_else(Vec::new, |(feed, plunge)| vec![feed, plunge]),
    }
}

/// The program is written from feeds of 0.001 mm/min. A feed near that has no word in it, or a wrong one.
fn too_low(feed: f64) -> bool {
    feed < 0.01 || ((feed * 1e3).round() / 1e3 - feed).abs() > 0.005 * feed
}

/// Give the draft of the operation `name` the speed `rpm`, or that of the tool. A turning feed is stored per
/// minute and posted per revolution, so it goes with the speed there: the chip stays what it was. A speed that
/// makes a feed too low to write changes nothing, and the status line says it.
fn put(state: &mut State, name: &str, op: &Operation, tool: &Tool, rpm: Option<f64>) -> bool {
    let of_tool = cutting_rows::rpm_in(&state.world, op.setup.as_deref(), tool);
    let (was, now) = (op.spindle_rpm.unwrap_or(of_tool), rpm.unwrap_or(of_tool));
    let mut first = model::find_by_name(&state.world, name).and_then(|e| model::stored_operation_of(&state.world, &e)).map(|op| op.params);
    let first: Vec<f64> = first.as_mut().map(per_rev_feeds).unwrap_or_default().into_iter().map(|f| *f).collect();
    let mut params = state.op_ui.params.clone();
    if was > 0.0 && now > 0.0 {
        for (i, feed) in per_rev_feeds(&mut params).into_iter().enumerate() {
            let next = near(*feed * now / was, first.get(i).copied());
            if next < *feed && too_low(next) {
                let u = state.units();
                *state.status = format!("spindle speed not changed: at {now:.0} rpm the feed of {} {}/rev is too low to write", units::len(*feed / was, u, 4), u.suffix());
                return false;
            }
            *feed = next;
        }
    }
    (state.op_ui.spindle_rpm, state.op_ui.params) = (rpm, params);
    true
}

/// `v`, or the number that it was before the last bits of the changes of speed: the one of the document, `first`,
/// or one with six decimals. So the first speed gives the first number back, after any speeds between.
fn near(v: f64, first: Option<f64>) -> f64 {
    first.into_iter().chain([(v * 1e6).round() / 1e6]).find(|n| (n - v).abs() <= 1e-12 * v.abs()).unwrap_or(v)
}

fn clear_button(ui: &mut Ui) -> bool {
    layout::small_button(ui, "Clear").on_hover_text("clear this operation's own speed and use the tool's").clicked()
}

fn field_row(ui: &mut Ui, state: &mut State, op_name: &str, op: &Operation, tool: &Tool) {
    let u = state.units();
    let diameter = speed_diameter(state, op, tool);
    let as_vc = state.spindle_as_vc && diameter.is_some();
    let d = diameter.unwrap_or_default();
    let shown = |rpm: f64| if as_vc { surface_speed(rpm, d, u) } else { rpm };
    let unit = if as_vc { vc_unit(u) } else { "rpm" };
    let own = op.spindle_rpm;
    let of_tool = cutting_rows::rpm_in(&state.world, op.setup.as_deref(), tool);
    let source = cutting_rows::speed_source(tool, stock_material::in_force(&state.world, op.setup.as_deref()));
    let max = machine_max(state, op);
    let feed = if turns(op) { "the feed per revolution stays" } else { "the feed stays as it is" };
    let menu = if as_vc { "rpm" } else { "a surface speed" };
    let help = format!(
        "The speed that '{op_name}' runs. \"(tool)\" says that it is the one of the tool '{}': {:.*} {unit} ({source}). A number that you type here is for this operation only, and {feed}. \"Clear\" goes back to the speed of the tool, which is set in the tool library. Click \"{unit}\" beside it to type {menu}.{}",
        op.tool,
        usize::from(as_vc),
        shown(of_tool),
        most(max)
    );
    let mut v = shown(own.unwrap_or(of_tool));
    let stood = v;
    let (mut clear, mut changed, mut switched, mut under) = (false, false, false, false);
    let typed = super::fields::text_number(ui, |ui| {
        prop_row_hint(ui, SPINDLE, &help, |ui| {
            // The field starts where its neighbours start, and leaves its unit, a button, and "Clear" their room
            // at the end. Where "Clear" does not fit it stands under the field; where the button does not fit,
            // the unit is in the field and the menu changes it.
            let number = |tail: &str| text_width(ui, &format!("{v:.1}{tail}")) + 2.0 * ui.spacing().button_padding.x;
            let (sign, end) = (button_room(ui, unit), button_room(ui, "Clear"));
            let has = |after: f32, tail: &str| ui.available_width() - after >= number(tail);
            let switch = diameter.is_some() && has(sign, "");
            let sign = if switch { sign } else { 0.0 };
            let word = if switch { String::new() } else { format!(" {unit}") };
            under = own.is_some() && !has(sign + end, &word);
            let after = sign + if own.is_some() && !under { end } else { 0.0 };
            let size = layout::number_size(ui, after);
            // In a panel too narrow for "(tool)" the number stays whole.
            let tail = format!("{word} (tool)");
            let suffix = if own.is_none() && has(after, &tail) { &tail } else { &word };
            let field = super::fields::numeric::Field { suffix, max_decimals: Some(1), size, ..super::fields::numeric::Field::new(10.0) };
            let r = super::fields::numeric::add(ui, &mut v, 0.0..=200_000.0, field);
            let r = layout::name_by_row(ui, r);
            changed = r.changed();
            let item = if as_vc { SHOW_RPM } else { SHOW_VC };
            let picked = solidcraft_ui_kit::Menu::context_items(&r, &[solidcraft_ui_kit::Item::action(item, item, "").on_if(diameter.is_some())]);
            switched = picked.is_some() || switch && layout::small_button(ui, unit).on_hover_text(format!("type {menu} here")).clicked();
            clear = own.is_some() && !under && clear_button(ui);
        });
    });
    if under {
        clear = prop_row(ui, "", clear_button);
    }
    vc_row(ui, own.unwrap_or(of_tool), diameter, turns(op), u);
    if switched {
        state.spindle_as_vc = !as_vc;
        return;
    }
    if clear {
        put(state, op_name, op, tool, None);
        return;
    }
    // The number that the field showed, typed again, keeps an own speed as it is.
    let again = typed.filter(|n| own.is_none() || (n - (stood * 10.0).round() / 10.0).abs() > 1e-9);
    let Some(v) = again.or_else(|| (changed && typed.is_none()).then_some(v)) else { return };
    let rpm = if as_vc { rpm_for(v, d, u) } else { Some(v) };
    if let Some(why) = refusal(rpm, as_vc, d) {
        *state.status = String::from(why);
    } else if let Some(r) = rpm {
        let (r, held) = hold_to_machine(r, max);
        if own.is_none_or(|cur| (r - cur).abs() >= 1e-6) && !put(state, op_name, op, tool, Some(r)) {
            return;
        }
        state.op_page.speed_held = held.clone().map(|note| (r, note));
        if let Some(note) = held {
            *state.status = note;
        }
    }
}

/// The room that a small button with the text `words` takes after a field.
fn button_room(ui: &Ui, words: &str) -> f32 {
    text_width(ui, words) + 2.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x
}

fn text_width(ui: &Ui, words: &str) -> f32 {
    ui.painter().layout_no_wrap(words.to_owned(), egui::TextStyle::Button.resolve(ui.style()), ui.visuals().text_color()).size().x.ceil()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_speed_and_rpm_invert_in_both_units() {
        // 10 mm cutter at 3183.1 rpm is 100 m/min (pi * 10 * 3183.1 / 1000).
        let vc = surface_speed(3183.0988618379, 10.0, Unit::Millimeters);
        assert!((vc - 100.0).abs() < 1e-6, "{vc}");
        // 1/2" (12.7 mm) at 1000 rpm: pi * 0.5 * 1000 / 12 = 130.9 SFM.
        let sfm = surface_speed(1000.0, 12.7, Unit::Inches);
        assert!((sfm - 130.899_693_899_6).abs() < 1e-6, "{sfm}");
        for u in [Unit::Millimeters, Unit::Inches] {
            let r = rpm_for(surface_speed(2500.0, 6.0, u), 6.0, u).expect("a speed");
            assert!((r - 2500.0).abs() < 1e-6, "{u:?}: {r}");
        }
        assert!(rpm_for(100.0, 0.0, Unit::Millimeters).is_none(), "no diameter, no rpm");
        assert!(rpm_for(-1.0, 6.0, Unit::Millimeters).is_none(), "a negative speed is none");
    }

    #[test]
    fn a_zero_diameter_is_named_as_the_cause_in_surface_mode() {
        let why = refusal(rpm_for(100.0, 0.0, Unit::Millimeters), true, 0.0).expect("refused");
        assert!(why.contains("tool diameter"), "{why}");
        let why = refusal(Some(0.0), false, 0.0).expect("refused");
        assert!(why.contains("must be above zero") && !why.contains("diameter"), "{why}");
        assert!(refusal(Some(3000.0), true, 6.0).is_none());
    }

    #[test]
    fn a_speed_over_the_machine_maximum_is_held_to_it() {
        let (r, note) = hold_to_machine(12_000.0, Some(10_000.0));
        assert_eq!(r, 10_000.0);
        assert!(note.is_some_and(|n| n.contains("10000")));
        assert_eq!(hold_to_machine(8_000.0, Some(10_000.0)), (8_000.0, None));
        assert_eq!(hold_to_machine(12_000.0, None), (12_000.0, None));
    }
}
