//! The tool editor's holder library picker (#793, #792): choose a
//! built-in holder (BT30 / BT40 / CAT40 or Tormach TTS, ER chuck or
//! Weldon, or a standalone ER chuck), set its gauge length and projection. The
//! editor's one Apply lands it (#8275), as `SetToolBody::library`. #2018: one Weldon row for each taper, its
//! bore the library's standard bore for the tool's shank. #2016: the tool keeps a reference to the
//! entry; the Profile table above shows its outline, and an edited
//! point makes it a drawn profile of its own. Provenance: our own
//! pane over `app::holder_library`; no vendor material consulted. #3895:
//! the tool library window's assembly group draws the same fields; #3930:
//! the tool shape window no longer does.

use egui::{Color32, Ui};
use solidcraft_ui_kit::check_status_line;

use camcraft_app::holder_library::{self, Clamp, HolderEntry, PickerRow};
use camcraft_app::units::{self, Unit};

use crate::state::State;

fn note_ink() -> Color32 {
    crate::egui_app::theme::current().tool_note
}

/// #3895: the picker - the pick, the
/// gauge length, the projection and what the pick is. The tool library
/// window's assembly group adds its own rows. #3930:
/// that group is the one place that draws the picker. #4336 (U10): the
/// rows read as the #3663 mock-up - Holder, Stick-out (the projection),
/// then the holder's own gauge length; the group shows the total and the
/// clamping-range check (`assembly_group`).
pub(super) fn holder_fields(ui: &mut Ui, state: &mut State, u: Unit) {
    let rows = holder_library::picker_rows();
    if camcraft_app::tool_body::drill_chuck::axial(state.tool_ui.tool_kind()) {
        quick_holders(ui, state, &rows);
    }
    let picked = state.tool_profile_ui.library.clone();
    let mut choose = None;
    super::layout::prop_row(ui, HOLDER, |ui| {
        let items: Vec<super::layout::SearchItem> = rows
            .iter()
            .map(|r| {
                let n = r.name();
                let mut it = super::layout::SearchItem::new(n.clone(), picked.as_deref() == Some(n.as_str()));
                it.hover = Some(describe_row(r, u));
                it
            })
            .collect();
        let short = picked.as_deref().map(|name| name.replace(holder_library::DRILL_CHUCK, "Drill chuck"));
        let shown = short.as_deref().unwrap_or("choose a holder");
        let (resp, chosen) = super::layout::searchable_combo(ui, "tool_library_holder", shown, 170.0, &items);
        // #7414: the Holder row's Edit door (a field request, #7202) gives
        // the pick the focus, so the request ends on a held focus.
        super::layout::field_ring::claim_focus(ui, resp.id);
        if let Some(i) = chosen {
            choose = rows.get(i).map(|r| r.name());
        }
        let picker = egui::InnerResponse::new((), resp);
        super::layout::name_by_row(ui, picker.response);
    });
    if let Some(n) = choose {
        state.pick_library_holder(&n);
    }
    let outside = state.tool_ui.flute_len + state.tool_ui.shank_len;
    let Some(n) = state.tool_profile_ui.library.clone() else {
        // #8277: always shown. Without a library holder it is where the
        // plain holder, the drawn body or the component stack stands: the
        // value that the drawing has.
        let at = super::tool_library_dialog::model::of(state).dims.stick_out;
        super::layout::prop_row_hint(ui, STICK_OUT, STICK_OUT_HINT, |ui| {
            super::layout::readout(ui, format!("{} {}", units::len(at, u, 3), u.suffix()))
        });
        lengths_note(ui, None, STICK_OUT_HINT);
        return;
    };
    let resolved = holder_library::resolve(&n, state.tool_ui.shank_d);
    let jaws = resolved.as_ref().is_ok_and(|e| matches!(e.clamp, Clamp::DrillChuck { .. }));
    let hint = if jaws { "Measure from the tip to the closed jaws. Leave out the part of the shank inside the chuck." } else { STICK_OUT_HINT };
    super::layout::prop_row_hint(ui, STICK_OUT, hint, |ui| {
        super::fields::num_row(ui, u, &mut state.tool_profile_ui.projection)
    });
    // A number typed in this frame is judged in this frame.
    state.settle_stick_out();
    let l = |v: f64| format!("{} {}", units::len(v, u, 3), u.suffix());
    let stick = state.tool_profile_ui.projection;
    let shank = stick - state.tool_ui.flute_len;
    let word = state.stick_out_word(&state.tool_ui, &state.tool_profile_ui);
    let differs = (word.is_none() && (stick - outside).abs() > 1e-6 && shank >= 0.0).then(|| {
        format!("Flutes and shank are {} together, the stick-out is {}: the shank outside the holder is then {}.", l(outside), l(stick), l(shank))
    });
    if let Some(word) = word {
        check_status_line(ui, "stick-out-word", &word.text(u), word.status());
    }
    lengths_note(ui, differs, hint);
    super::layout::prop_row_hint(
        ui,
        HOLDER_GAUGE,
        "the holder's own length: from the gauge line (the spindle face) to its nose face",
        |ui| super::fields::num_row(ui, u, &mut state.tool_profile_ui.gauge),
    );
    // What the pick is: the entry as the tool's shank resolves it (a
    // Weldon row takes its bore from the shank, #2018), else the row.
    let what = resolved.map(|e| describe(&e, u)).ok().or_else(|| {
        holder_library::picker_rows().into_iter().find(|r| r.name() == n).map(|r| describe_row(&r, u))
    });
    if let Some(w) = what {
        ui.colored_label(note_ink(), w);
    }
    if jaws && !camcraft_app::tool_body::drill_chuck::axial(state.tool_ui.tool_kind()) {
        super::layout::note(ui, camcraft_app::tool_body::drill_chuck::SIDE_LOAD);
    }
}

/// Offer a pair on the same taper. A pick changes only the draft.
fn quick_holders(ui: &mut Ui, state: &mut State, rows: &[PickerRow]) {
    let picked = state.tool_profile_ui.library.as_deref();
    let d = state.tool_ui.shank_d;
    let mount = super::tool_library_dialog::holders::machine_taper(state);
    let current = picked.and_then(|n| holder_library::resolve(n, d).ok()).and_then(|e| e.taper);
    let taper = mount.as_deref().or(current.map(|t| t.name)).unwrap_or("BT40");
    let mut fits = rows.iter().filter_map(|row| match row {
        PickerRow::Entry(e) if e.taper.is_some_and(|t| t.name.eq_ignore_ascii_case(taper)) && e.fits_shank(d).is_ok() => Some(e),
        _ => None,
    });
    let chuck = fits.clone().filter(|e| matches!(e.clamp, Clamp::DrillChuck { .. }))
        .min_by_key(|e| !matches!(e.clamp, Clamp::DrillChuck { max_shank: 13.0, .. }));
    let Some(chuck) = chuck else { return };
    super::layout::prop_row(ui, "Round shank", |ui| {
        let er = fits.find(|e| matches!(e.clamp, Clamp::Er(_)));
        for (label, entry) in [("ER", er), ("Drill chuck", Some(chuck))] {
            if let Some(entry) = entry
                && super::layout::button(ui, label).on_hover_text(entry.name()).clicked()
            {
                state.pick_library_holder(&entry.name());
            }
        }
    });
}

/// #4336: the row labels of the picker.
pub(crate) const HOLDER: &str = "Holder";
pub(crate) const STICK_OUT: &str = "Stick-out (tip to holder)";
/// #8277: what to measure, and one example with every length.
pub(crate) const STICK_OUT_HINT: &str = "Measure from the tip to the face of the holder. Do not include the part in the collet.";
pub(crate) const EXAMPLE: &str = "Example: a tool of 80 mm overall with 20 mm flutes, clamped 30 mm deep: flute length 20, shank outside the holder 30, stick-out 50.";
pub(crate) const HOLDER_GAUGE: &str = "Holder gauge length";

/// The lines under the stick-out: what to measure, and a word when the three
/// lengths do not agree (#8277).
fn lengths_note(ui: &mut Ui, differs: Option<String>, hint: &str) {
    super::layout::note(ui, hint);
    super::layout::note(ui, EXAMPLE);
    if let Some(line) = differs {
        ui.colored_label(note_ink(), line);
    }
}

/// One line on what a picker row is: an entry as [`describe`] says, or
/// a taper's Weldon or shrink-fit row with the bores it takes the tool's
/// shank into.
fn describe_row(r: &PickerRow, u: Unit) -> String {
    match r {
        PickerRow::Entry(e) => describe(e, u),
        PickerRow::Weldon { taper: t, bores } | PickerRow::Shrink { taper: t, bores } | PickerRow::Hydraulic { taper: t, bores } => {
            let l = |v: f64| units::len(v, u, 2);
            let b: Vec<String> = bores.iter().map(|b| format!("Ø{}", l(*b))).collect();
            let kind = match r {
                PickerRow::Shrink { .. } => "shrink fit",
                PickerRow::Hydraulic { .. } => "hydraulic expansion",
                _ => "Weldon",
            };
            format!(
                "{} {} Ø{} × {} {}; {kind}, bore for the tool's shank: {}",
                t.name,
                t.ring,
                l(t.flange_d),
                l(t.flange_t),
                u.suffix(),
                b.join(", ")
            )
        }
    }
}

/// One line on what the entry is: flange, then nut or body.
fn describe(e: &HolderEntry, u: Unit) -> String {
    let l = |v: f64| units::len(v, u, 2);
    let nose = match e.clamp {
        Clamp::DrillChuck { min_shank, max_shank, nose_d, body_d } => format!(
            "Keyless drill chuck Ø{}–{}, nose Ø{}, sleeve Ø{}",
            l(min_shank), l(max_shank), l(nose_d), l(body_d)
        ),
        Clamp::Er(er) => format!(
            "{} nut Ø{} × {}, collets Ø{}-{}",
            er.name,
            l(er.nut_d),
            l(er.nut_len),
            l(er.min_bore),
            l(er.max_bore)
        ),
        Clamp::Weldon { bore, body_d } => format!("Weldon bore Ø{}, body Ø{}", l(bore), l(body_d)),
        Clamp::Shrink { bore, nose_d, body_d } => {
            format!("shrink-fit bore Ø{}, nose Ø{}, body Ø{}", l(bore), l(nose_d), l(body_d))
        }
        Clamp::Hydraulic { bore, nose_d, body_d } => {
            format!("hydraulic expansion bore Ø{}, tool side Ø{}, body Ø{}", l(bore), l(nose_d), l(body_d))
        }
    };
    match e.taper {
        Some(t) => format!("{} {} Ø{} × {} {}; {nose}", t.name, t.ring, l(t.flange_d), l(t.flange_t), u.suffix()),
        None => format!("straight-shank chuck {}; {nose}", u.suffix()),
    }
}
