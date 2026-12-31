//! The Stock group of the Setup home (the active setup's stock), split out of `pages.rs` and
//! laid out like the WCS page (#1440, after #739): the size first (shape,
//! size, material), the rest in named groups under it. Flow slice 6: the
//! size is the room around the model ("Around the model": Add sides, Add
//! top, Add bottom, with the resulting block under them) or a typed block
//! ("Fixed size"). There is no Apply button: a committed field is one
//! undoable `SetStockPose` (`setup_commit`). A stock that the window proposed
//! says so until the user takes it or sets it (`stock_proposal`).
//! #2015: a row states the stock's workpiece material.
//!
//! Provenance: behaviour specced from published CAM stock-setup practice;
//! the layout is our own over the `layout` form helpers; no vendor material.

use egui::{RichText, Ui};

use camcraft_app::stock::StockShape;
use camcraft_app::units::Unit;
use camcraft_app::{model, setup, stock_fit, stock_proposal};

use crate::state::{CommandKind, ErrorScope, State, StockEdit};

use super::fields::{combo, combo_owned, num, numeric};
use super::setup_home::says;
use super::layout::{Look, Seg, choice_line, group, kit_segments, prop_row};

/// The titles of the folds with a line of their own (`setup_home::says`).
pub(super) const POSITION: &str = "Position and rotation";
pub(super) const PROFILES: &str = "Profiles";
/// The two ways to size a box or a cylinder, in the order of the choice.
pub(super) const SIZES: [&str; 2] = ["Around the model", "Fixed size"];
/// What the page says while nobody confirmed the proposed stock, and the
/// button that takes it as it is.
pub(super) const PROPOSED: &str = "Proposed around the model. Operations generate when you use it or set it.";
pub(super) const USE_STOCK: &str = "Use this stock";
/// What the page says while the setup has no stock and no model.
pub(super) const NO_STOCK: &str = "No stock yet. Import a model and a block is proposed around it, or type a size below to set one.";
/// The extra length of a lathe's bar at the chuck side.
pub(super) const CLAMP: &str = "Add to clamp";
/// The sides of a box fitted by a room on each side, in `fit_sides` order.
const SIDES: [&str; 6] = ["Add -X", "Add +X", "Add -Y", "Add +Y", "Add bottom", "Add top"];

/// The stock in one screen: the shape, the size and the material.
pub(super) fn stock_body(ui: &mut Ui, state: &mut State) {
    let u = state.units();
    let active = setup::active(&state.world);
    // Drop an answer of an earlier field: only the fields of this page count.
    numeric::take_text_commit(ui);
    if stock_proposal::of_setup(&state.world, active.as_deref()) {
        ui.add(egui::Label::new(PROPOSED).wrap());
        // The one thing the page asks for: its primary button.
        if super::layout::kit_primary(ui, true, USE_STOCK).clicked() {
            state.stock_ui.edit = Some(StockEdit::Confirm);
        }
    }
    // The walk of 22 Dec: with no stock and no model the numbers below read
    // as a stock that the view did not draw. Say that there is none yet.
    let none = setup::stock_entity(&state.world, active.as_deref()).is_none() && !has_part(state);
    if none {
        ui.add(egui::Label::new(NO_STOCK).wrap());
    }
    shape_row(ui, state);
    size_rows(ui, state, u);
    if let Some(line) = size_line(state, u) {
        ui.label(line);
    }
    // #197: the models' size, beside the numbers it informs.
    match super::stock_info::part_size_lines(&state.world, u) {
        Some([size, extents]) => {
            ui.label(RichText::new(size).weak()).on_hover_text(extents);
        }
        None if none => {}
        None => {
            ui.label(RichText::new("No models yet - load one to see its size.").weak());
        }
    }
    super::stock_material_row::stock_material_row(ui, state);
}

/// What a job needs now and then: the place and the turn, the room on each
/// side, the profiles and the operations made from the stock. The unit is a
/// preference of new projects (D38), not a field of the stock.
pub(super) fn stock_more(ui: &mut Ui, state: &mut State) {
    let u = state.units();
    let _ = says::fold(ui, state, POSITION, false, |ui, state| position_fields(ui, state, u));
    delete_row(ui, state);
    // #1863 / #2679: profiles placed on this stock's top.
    let profiles = says::fold(ui, state, PROFILES, true, super::stock_profiles::profiles_group);
    if !profiles && let Some(draft) = &mut state.sketch_ui.text {
        draft.picking = false;
    }
    group(ui, super::stock_quick_op::GROUP, None, |ui| super::stock_quick_op::group_body(ui, state));
    // #3196: face this block to height from numbers, one undo step.
    group(ui, super::stock_face_to_size::GROUP, None, |ui| super::stock_face_to_size::group_body(ui, state));
    // #4476: a Drill, Bore or Thread from a hole pattern, one undo step.
    group(ui, super::stock_quick_op::hole_pattern::GROUP, None, |ui| super::stock_quick_op::hole_pattern::group_body(ui, state));
}

/// The edit that a changed size field makes: a fixed size and a model's own
/// shape are the draft as it stands, else the room around the model.
fn edit_of(state: &State) -> StockEdit {
    if state.stock_ui.fixed || state.stock_ui.shape == 2 || !has_part(state) { StockEdit::Pose } else { StockEdit::Fit }
}

fn has_part(state: &State) -> bool {
    stock_fit::part_bounds(&state.world, setup::active(&state.world).as_deref()).is_some()
}

fn shape_row(ui: &mut Ui, state: &mut State) {
    let before = state.stock_ui.shape;
    choice_line(ui, true, |ui| {
        let opts = [Seg::new(0_i32, "Box"), Seg::new(1, "Cylinder"), Seg::new(2, "From model")];
        kit_segments(ui, "Stock shape", &mut state.stock_ui.shape, &opts, Look::Inline);
    });
    if state.stock_ui.shape == before {
        return;
    }
    if state.error_for(ErrorScope::Setup).is_some() {
        // A refusal describes the previous shape, including its status echo.
        if let Some((_, msg)) = state.feedback.take()
            && state.status == msg
        {
            *state.status = String::from("ready");
        }
        state.feedback_ctx = None;
        state.feedback_at = None;
        state.feedback_ghost = None;
    }
    if state.stock_ui.shape != 2 {
        state.stock_ui.edit = Some(edit_of(state));
    } else if let Some(source) = sources(state).pop() {
        state.stock_ui.source = source;
        if proposed_now(state) {
            take_the_models_place(&mut state.stock_ui);
        }
        state.stock_ui.edit = Some(StockEdit::Pose);
    }
}

fn sides_differ(sides: &[f64; 6]) -> bool {
    sides[..4].iter().any(|s| s != &sides[0])
}

/// The four sides of a box that shows one field for them: that field is not
/// the room of each side.
pub(super) fn sides_line([x0, x1, y0, y1, ..]: &[f64; 6], u: Unit) -> String {
    let [a, b, c, d] = [x0, x1, y0, y1].map(|v| super::stock_info::shown_len(*v, u));
    format!("The four sides differ: -X {a}, +X {b}, -Y {c}, +Y {d} {}. A number in \"Add sides\" makes them equal.", u.suffix())
}

/// The size of the chosen shape, or the source picker.
fn size_rows(ui: &mut Ui, state: &mut State, u: Unit) {
    if state.stock_ui.shape == 2 {
        return source_rows(ui, state);
    }
    let around = has_part(state);
    let proposed = stock_proposal::of_setup(&state.world, setup::active(&state.world).as_deref());
    let mut mode = usize::from(state.stock_ui.fixed || !around);
    let lathe = camcraft_app::part_in_spindle::work_kind(&state.world, setup::active(&state.world).as_deref()) == camcraft_app::machine::Kind::Lathe;
    ui.push_id("stock_size_grid", |ui| {
        if around {
            prop_row(ui, "Size", |ui| combo(ui, "stock_size_mode", &mut mode, &SIZES));
        }
        let s = &mut state.stock_ui;
        let mut fields: Vec<(&str, &mut f64)> = match (mode, s.shape) {
            (1, 1) => vec![("Diameter", &mut s.diameter), ("Height", &mut s.height)],
            (1, _) => vec![("Length (X)", &mut s.dx), ("Width (Y)", &mut s.dy), ("Height (Z)", &mut s.dz)],
            (_, 1) if lathe => vec![("Add all round", &mut s.fit_margin), (CLAMP, &mut s.fit_clamp)],
            (_, 1) => vec![("Add all round", &mut s.fit_margin)],
            _ if s.fit_per_side => SIDES.into_iter().zip(s.fit_sides.iter_mut()).collect(),
            _ => {
                let [x0, _, _, _, bottom, top] = &mut s.fit_sides;
                vec![("Add sides", x0), ("Add top", top), ("Add bottom", bottom)]
            }
        };
        let was: Vec<u64> = fields.iter().map(|(_, v)| v.to_bits()).collect();
        let mut first_typed = false;
        for (k, (label, v)) in fields.iter_mut().enumerate() {
            prop_row(ui, label, |ui| num(ui, u, v));
            if k == 0 {
                first_typed = numeric::take_text_commit(ui);
            }
        }
        let changed: Vec<bool> = fields.iter().zip(was).map(|((_, v), was)| v.to_bits() != was).collect();
        let edited = changed.iter().any(|c| *c);
        // The first field of a box around the model is the one for all four
        // sides; only an edit of it spreads over them.
        let sides_edited = changed.first().copied().unwrap_or(false);
        drop(fields);
        // A number typed and entered is the user's word, also when it is the
        // number that stood there: it states a proposal, and it makes the
        // stock of a page that has none.
        let typed = numeric::take_text_commit(ui) || first_typed;
        // Of four different sides the field shows the first: the same number,
        // typed, is an edit of the others.
        let folded = mode == 0 && s.shape == 0 && !s.fit_per_side;
        let evened = folded && first_typed && sides_differ(&s.fit_sides);
        if folded && (sides_edited || evened) {
            let side = s.fit_sides[0];
            s.fit_sides[..4].fill(side);
        }
        if edited || evened {
            s.edit = Some(if mode == 0 { StockEdit::Fit } else { StockEdit::Pose });
        } else if typed && s.edit.is_none() {
            s.edit = Some(if proposed { StockEdit::Confirm } else if mode == 0 { StockEdit::Fit } else { StockEdit::Pose });
        }
    });
    if lathe && mode == 0 && state.stock_ui.shape == 1 && state.stock_ui.fit_clamp > 0.0 {
        ui.label(format!("= {} {} to clamp, at the chuck side", super::stock_info::shown_len(state.stock_ui.fit_clamp, u), u.suffix()));
    }
    if around && (mode == 1) != state.stock_ui.fixed {
        state.stock_ui.fixed = mode == 1;
        // "Around the model" is the block around the model from here on; the
        // step to "Fixed size" keeps the block and opens its numbers.
        if mode == 0 {
            state.stock_ui.edit = Some(StockEdit::Fit);
        }
    }
    if mode == 0 && state.stock_ui.shape == 0 {
        let s = &state.stock_ui;
        if !s.fit_per_side && sides_differ(&s.fit_sides) {
            ui.label(sides_line(&s.fit_sides, u));
        }
        ui.checkbox(&mut state.stock_ui.fit_per_side, "Each side on its own")
            .on_hover_text("A room of its own on each side of the box"); // #198
    }
}

/// Is the stock of the active setup a proposal? Only the place of a proposed
/// block is nobody's word; a stated stock that the user moved on purpose keeps
/// its place (the rule of `SetStock` for a place that is not the identity).
fn proposed_now(state: &State) -> bool {
    stock_proposal::of_setup(&state.world, setup::active(&state.world).as_deref())
}

/// A stock made from a model stands where that model stands: the place and
/// the turn of the draft go to the identity, which `SetStock` reads as "take
/// the model's own place". The box that stood there before (a proposal) must
/// not carry its place over to the model.
fn take_the_models_place(s: &mut crate::state::StockUi) {
    s.x = 0.0;
    s.y = 0.0;
    s.z = 0.0;
    s.axis = camcraft_app::geometry::stock_axis::StockAxis::Z;
    s.angles_deg = [0.0; 3];
}

/// The parts that can be the stock, as the op Source picker: no fixture.
fn sources(state: &State) -> Vec<String> {
    model::model_entities(&state.world).into_iter().filter(|(_, e)| !model::is_fixture(&state.world, e)).map(|(n, _)| n).collect()
}

fn source_rows(ui: &mut Ui, state: &mut State) {
    let models = sources(state);
    if models.is_empty() {
        ui.label("No models to take stock from.");
        // The raw-stock row (and its hint) shows with no models too.
        super::raw_stock_row::raw_stock_row(ui, state);
        return;
    }
    ui.push_id("stock_source_grid", |ui| {
        prop_row(ui, "Source", |ui| {
            let mut idx = models.iter().position(|m| *m == state.stock_ui.source).unwrap_or(models.len() - 1);
            let before = idx;
            combo_owned(ui, "stk_src", &mut idx, &models);
            // #3261: the draft holds the part the picker shows. Only a pick
            // is an edit: a page that opens changes no stock.
            if let Some(shown) = models.get(idx).or(models.last())
                && state.stock_ui.source != *shown
            {
                state.stock_ui.source = shown.clone();
                if idx != before {
                    if proposed_now(state) {
                        take_the_models_place(&mut state.stock_ui);
                    }
                    state.stock_ui.edit = Some(StockEdit::Pose);
                }
            }
        });
    });
    super::raw_stock_row::raw_stock_row(ui, state);
}

/// The result line: "= 89.000 × 200.000 × 24.000 mm", read off the document.
fn size_line(state: &State, u: Unit) -> Option<String> {
    let active = setup::active(&state.world);
    let e = setup::stock_entity(&state.world, active.as_deref())?;
    let len = |v: f64| super::stock_info::shown_len(v, u);
    Some(match model::stock_def_of(&state.world, &e)? {
        StockShape::Box { dx, dy, dz } => format!("= {} \u{d7} {} \u{d7} {} {}", len(dx), len(dy), len(dz), u.suffix()),
        StockShape::Cylinder { diameter, height } => format!("= \u{d8} {} \u{d7} {} {}", len(diameter), len(height), u.suffix()),
        StockShape::FromModel { source } => format!("= the shape of {source}"),
    })
}

fn position_fields(ui: &mut Ui, state: &mut State, u: Unit) {
    // Around the model the place follows from the parts; the turn does not.
    let edit = edit_of(state);
    numeric::take_text_commit(ui);
    if edit == StockEdit::Pose {
        let proposed = stock_proposal::of_setup(&state.world, setup::active(&state.world).as_deref());
        ui.push_id("stock_position_grid", |ui| {
            let s = &mut state.stock_ui;
            let was = [s.x, s.y, s.z].map(f64::to_bits);
            for (label, v) in [("X center", &mut s.x), ("Y center", &mut s.y), ("Z bottom", &mut s.z)] {
                prop_row(ui, label, |ui| num(ui, u, v));
            }
            let typed = numeric::take_text_commit(ui);
            if [s.x, s.y, s.z].map(f64::to_bits) != was {
                s.edit = Some(StockEdit::Pose);
            } else if typed && s.edit.is_none() {
                s.edit = Some(if proposed { StockEdit::Confirm } else { StockEdit::Pose });
            }
        });
    }
    let was = (state.stock_ui.axis, state.stock_ui.angles_deg.map(f64::to_bits));
    super::stock_axis_rows::axis_rows(ui, &mut state.stock_ui);
    // Custom opens its angles; the turn changes with the first one.
    let now = (state.stock_ui.axis, state.stock_ui.angles_deg.map(f64::to_bits));
    if now != was {
        state.stock_ui.edit = Some(edit);
    }
}

fn delete_row(ui: &mut Ui, state: &mut State) {
    // The page edits the ACTIVE setup's stock entity (M3.2 A): with no
    // setups in the document this resolves to the old global "Stock".
    let active = setup::active(&state.world);
    if setup::stock_entity(&state.world, active.as_deref()).is_some() && super::layout::button(ui, "Delete stock").clicked() {
        let name = setup::stock_entity_name(&state.world, active.as_deref());
        state.queue(CommandKind::DeleteByName(name));
    }
}
