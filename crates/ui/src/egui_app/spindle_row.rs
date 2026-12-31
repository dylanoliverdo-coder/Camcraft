//! The Feeds tab's editable spindle speed (#225): rpm, or the cutting
//! (surface) speed through the tool's diameter - m/min in a millimetre
//! document, SFM in an inch one. The speed lives on the op's tool (the
//! post reads `Tool::rpm`), so a committed value is one undoable
//! `ChangeTool`, the same law the tool-material and flutes rows beside it
//! keep; a drag commits on release, typing on Enter / focus loss, never
//! once per frame. Provenance: the handbook relation Vc = pi D n
//! (machine-tool handbooks; `camcraft_tools::cutting` uses the same).

use egui::{Id, Ui};

use camcraft_app::posting;
use camcraft_app::schema::Operation;
use camcraft_app::tool_cutting;
use camcraft_app::tools::Tool;
use camcraft_app::units::{self, Unit};

use super::layout::{prop_row_hint, prop_row_short};
use crate::state::{CommandKind, State};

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

/// #8143: the `ChangeTool` that sets the speed that posts for `material` to
/// `rpm`: it writes the tool's row in force (`cutting_rows::with_row_speed`),
/// or `None` when `rpm` is not usable or is the speed that posts already.
pub(super) fn set_row_rpm(name: &str, tool: &Tool, material: Option<camcraft_app::tools::WorkMaterial>, now: f64, rpm: f64) -> Option<CommandKind> {
    if !(rpm.is_finite() && rpm > 0.0) || (rpm - now).abs() < 1e-6 {
        return None;
    }
    let tool = camcraft_app::cutting_rows::with_row_speed(tool, material, rpm, None);
    Some(CommandKind::ChangeTool { name: name.to_owned(), tool })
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

/// The row: the speed in the chosen unit, the rpm / surface switch, and
/// the commit law above.
pub(super) fn row(ui: &mut Ui, state: &mut State, name: &str, tool: &Tool, op: &Operation) {
    let u = state.units();
    let as_vc = state.spindle_as_vc;
    // #8143: the speed that posts is the row's for the op's material, not `tool.rpm`.
    let material = camcraft_app::stock_material::in_force(&state.world, op.setup.as_deref());
    let posted = camcraft_app::cutting_rows::rpm_in(&state.world, op.setup.as_deref(), tool);
    let source = camcraft_app::cutting_rows::speed_source(tool, material);
    let shown = if as_vc { surface_speed(posted, tool.diameter, u) } else { posted };
    let suffix = match (as_vc, u) {
        (false, _) => " rpm",
        (true, Unit::Millimeters) => " m/min",
        (true, Unit::Inches) => " SFM",
    };
    let spindle_max = camcraft_app::machine::of_setup(&state.world, op.setup.as_deref()).1.and_then(|m| m.spindle_max);
    let help = format!(
        "The speed that the tool '{name}' gives for this material: {posted:.0} rpm ({source}). A change is for the tool: each operation on it {} that has no speed of its own runs the new speed.{}",
        if camcraft_app::cutting_rows::row_in(tool, material).is_some_and(|r| r.material.is_some()) { "in this material" } else { "in a material without a row" },
        most(spindle_max)
    );
    let mut flip = false;
    let mut commit = None;
    prop_row_hint(ui, "Spindle speed", &help, |ui| {
        // A draft rides egui's temp memory while the field is held, so
        // a drag or a half-typed number is not a command per frame.
        let id = Id::unique(("spindle_speed", name, as_vc));
        let mut v = ui.data(|d| d.get_temp::<f64>(id)).unwrap_or(shown);
        // #5038: the seam's commit policy - typed text waits for Enter, Tab
        // or focus loss, and focus without typing writes nothing.
        let unit = if as_vc { "surface" } else { "rpm" };
        // In a card the field leaves the unit switch its room.
        let size = super::layout::number_size(ui, button_room(ui, unit));
        let field = super::fields::numeric::Field { suffix, max_decimals: Some(1), size, ..super::fields::numeric::Field::new(10.0) };
        let resp = super::fields::numeric::add(ui, &mut v, 0.0..=200_000.0, field);
        let resp = super::layout::name_by_row(ui, resp);
        if resp.dragged() || resp.has_focus() {
            ui.data_mut(|d| d.insert_temp(id, v));
        }
        if resp.drag_stopped() || (resp.changed() && !resp.dragged() && !resp.has_focus()) {
            ui.data_mut(|d| d.remove::<f64>(id));
            // A drag that ends where it began is no edit.
            if v.to_bits() != shown.to_bits() {
                commit = Some(v);
            }
        }
        // #5268: a field that is neither focused nor dragged holds no
        // draft, so a Tab out or an Escape never keeps a stale number.
        if !resp.has_focus() && !resp.dragged() {
            ui.data_mut(|d| d.remove::<f64>(id));
        }
        // Left to right (#5962): the field, then the unit toggle beside it.
        if ui.small_button(unit).on_hover_text("show the speed as rpm or as surface (cutting) speed").clicked() {
            flip = true;
        }
    });
    if flip {
        state.spindle_as_vc = !as_vc;
    }
    if let Some(v) = commit {
        let rpm = if as_vc { rpm_for(v, tool.diameter, u) } else { Some(v) };
        if let Some(why) = refusal(rpm, as_vc, tool.diameter) {
            *state.status = String::from(why);
        } else if let Some(r) = rpm {
            // #6878, #8143: `ChangeTool` holds the row in force to its setup's machine maximum and says so.
            if let Some(cmd) = set_row_rpm(name, tool, material, posted, r) {
                state.pending.push_back(cmd);
            }
        }
    }
}

/// The name of the operation's own speed, for a screen reader and the command search; the row's label is short.
const OWN_SPEED: &str = "Operation spindle speed";

/// Per-operation spindle speed override row (#5172), an edit of the page's
/// draft: `op` is the drafted operation. Without one the field shows the speed
/// of the tool, "(tool)"; a number that is typed there is this operation's own.
/// It shows rpm or surface speed, as the `rpm` / `surface` switch of the row above says, and
/// "Clear" at the end of the row gives the speed back to the tool.
pub(super) fn op_row(ui: &mut Ui, state: &mut State, op_name: &str, op: &Operation, tool: &Tool) {
    if !posting::spins_spindle(tool.kind) {
        return;
    }
    let u = state.units();
    let as_vc = state.spindle_as_vc;
    let shown = |rpm: f64| if as_vc { surface_speed(rpm, tool.diameter, u) } else { rpm };
    let unit = match (as_vc, u) {
        (false, _) => "rpm",
        (true, Unit::Millimeters) => "m/min",
        (true, Unit::Inches) => "SFM",
    };
    let own = op.spindle_rpm;
    let of_tool = format!(" {unit} (tool)");
    let source = camcraft_app::cutting_rows::speed_source(tool, camcraft_app::stock_material::in_force(&state.world, op.setup.as_deref()));
    let spindle_max = camcraft_app::machine::of_setup(&state.world, op.setup.as_deref())
        .1
        .and_then(|m| m.spindle_max);
    let help = format!(
        "A speed for '{op_name}' only. \"(tool)\" says that it has none of its own and runs what the tool '{}' gives: {:.*} {unit} ({source}). A number that you type here does not change the tool. \"Clear\" goes back to the speed of the tool.{}",
        op.tool,
        usize::from(as_vc),
        shown(tool.rpm),
        most(spindle_max)
    );
    let mut v = shown(own.unwrap_or(tool.rpm));
    let stood = v;
    let (mut clear, mut changed) = (false, false);
    let typed = super::fields::text_number(ui, |ui| {
        prop_row_short(ui, "Operation speed", OWN_SPEED, &help, |ui| {
            // The field starts where its neighbours start, and leaves "Clear" its room at the end.
            let after = if own.is_some() { button_room(ui, "Clear") } else { 0.0 };
            let size = super::layout::number_size(ui, after);
            // In a panel too narrow for "(tool)" the number and its unit stay whole.
            let suffix = if own.is_none() && size.is_none_or(|s| text_width(ui, &format!("{v:.1}{of_tool}")) + 2.0 * ui.spacing().button_padding.x <= s.x) { &of_tool } else { of_tool.trim_end_matches(" (tool)") };
            let field = super::fields::numeric::Field { suffix, max_decimals: Some(1), size, ..super::fields::numeric::Field::new(10.0) };
            let r = super::fields::numeric::add(ui, &mut v, 0.0..=200_000.0, field);
            r.ctx.accesskit_node_builder(r.id, |b| b.set_label(OWN_SPEED));
            changed = r.changed();
            clear = own.is_some() && ui.small_button("Clear").on_hover_text("clear this operation's override and use the tool's speed").clicked();
        });
    });
    if clear {
        state.op_ui.spindle_rpm = None;
        return;
    }
    // The number that the field showed, typed again, keeps an own speed as it is.
    let again = typed.filter(|n| own.is_none() || (n - (stood * 10.0).round() / 10.0).abs() > 1e-9);
    let Some(v) = again.or_else(|| (changed && typed.is_none()).then_some(v)) else { return };
    let rpm = if as_vc { rpm_for(v, tool.diameter, u) } else { Some(v) };
    if let Some(why) = refusal(rpm, as_vc, tool.diameter) {
        *state.status = String::from(why);
    } else if let Some(r) = rpm {
        let (r, held) = hold_to_machine(r, spindle_max);
        if own.is_none_or(|cur| (r - cur).abs() >= 1e-6) {
            state.op_ui.spindle_rpm = Some(r);
        }
        state.op_page.speed_held = held.clone().map(|note| (r, note));
        if let Some(note) = held {
            *state.status = note;
        }
    }
}

fn text_width(ui: &Ui, words: &str) -> f32 {
    ui.painter().layout_no_wrap(words.to_owned(), egui::TextStyle::Button.resolve(ui.style()), ui.visuals().text_color()).size().x.ceil()
}

/// The limit of the machine, as the last words of a help text.
fn most(spindle_max: Option<f64>) -> String {
    spindle_max.map_or_else(String::new, |hi| format!(" The machine turns {hi:.0} rpm at most."))
}

/// The room that a small button with the text `words` takes after a field.
fn button_room(ui: &Ui, words: &str) -> f32 {
    text_width(ui, words) + 2.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x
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
    fn a_new_speed_is_one_change_tool_and_a_same_or_bad_one_is_none() {
        let (name, tool) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").expect("catalog");
        match set_row_rpm(name, &tool, None, tool.rpm, 9000.0) {
            Some(CommandKind::ChangeTool { name: n, tool: t }) => {
                assert_eq!(n, name);
                assert_eq!(t.rpm, 9000.0);
                assert_eq!(Tool { rpm: tool.rpm, ..t }, tool, "only the speed changes");
            }
            other => panic!("expected a ChangeTool, got {other:?}"),
        }
        assert!(set_row_rpm(name, &tool, None, tool.rpm, tool.rpm).is_none(), "the same speed is no command");
        assert!(set_row_rpm(name, &tool, None, tool.rpm, 0.0).is_none() && set_row_rpm(name, &tool, None, tool.rpm, f64::NAN).is_none());
    }

    #[test]
    fn the_speed_field_writes_the_row_that_posts() {
        use camcraft_app::tool_cutting_rows::CuttingRow;
        use camcraft_app::tools::WorkMaterial;
        let (name, tool) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").expect("catalog");
        let steel = Some(WorkMaterial::MildSteel);
        let tool = Tool { cutting: vec![CuttingRow::plain(steel, 1500.0, 120.0)], ..tool };
        let Some(CommandKind::ChangeTool { tool: t, .. }) = set_row_rpm(name, &tool, steel, 1500.0, 1800.0) else {
            panic!("a new speed is one ChangeTool");
        };
        assert_eq!((t.rpm, t.cutting[0].rpm), (tool.rpm, 1800.0), "the steel row moves; the tool's own speed stays");
        let Some(CommandKind::ChangeTool { tool: t, .. }) = set_row_rpm(name, &tool, None, tool.rpm, 8000.0) else {
            panic!("a new speed is one ChangeTool");
        };
        assert_eq!((t.rpm, t.cutting[0].rpm), (8000.0, 1500.0), "no row names the material: the tool's own speed moves");
        assert!(set_row_rpm(name, &tool, steel, 1500.0, 1500.0).is_none());
    }

    #[test]
    fn a_row_speed_over_the_machine_maximum_lands_held_and_the_status_line_says_so() {
        use camcraft_app::commands::{AddTool, LoadMachine, SetStock, SetStockMaterial};
        use camcraft_app::{machine::Machine, model, stock::StockShape, tool_cutting_rows::CuttingRow, tools::WorkMaterial};
        let steel = Some(WorkMaterial::MildSteel);
        let (_, tool) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").expect("catalog");
        let tool = Tool { cutting: vec![CuttingRow::plain(steel, 1500.0, 120.0)], ..tool };
        let mut st = State::new();
        let mill = Machine { model: "HoldMill".into(), spindle_max: Some(12_000.0), ..Default::default() };
        st.history.execute(&st.world, LoadMachine::new(&st.world, "hold.mch".into(), Some(mill)).expect("machine"));
        st.history.execute(&st.world, AddTool::new(&st.world, "EM", tool.clone()).expect("tool"));
        st.history.execute(&st.world, SetStock::new(&st.world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
        st.history.execute(&st.world, SetStockMaterial::new(&st.world, steel).expect("steel stock"));
        // What the field commits for a typed 30000.
        st.pending.push_back(set_row_rpm("EM", &tool, steel, 1500.0, 30_000.0).expect("a new speed"));
        st.drain_actions();
        let t = model::find_by_name(&st.world, "EM").and_then(|e| model::tool_of(&st.world, &e)).expect("tool");
        assert_eq!((t.cutting[0].rpm, t.rpm), (12_000.0, tool.rpm), "the row lands at the maximum");
        assert!(st.status.contains("Mild steel row held to the machine's maximum 12000"), "{}", *st.status);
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
