//! #3895 (U4 of #3663): the assembly group of the tool library window's
//! Tool tab - the holder pick (`tool_holder_picker`), the gauge length,
//! the projection (the stick-out), their read-only total, what Apply
//! holder would refuse (by name, before the click), a holder taper that
//! is not the machine's `tooling.spindle_mount`. The values are the
//! window's own holder draft (`ToolEditorView::holder`); only Apply
//! holder lands them, as the one undoable `SetToolBody::library`.
//! #3898 (U7): the component stack (`stack`) stands below the holder.
//! #4336 (U10): the group reads as the #3663 mock-up - the heading says
//! what it is for; Holder, Stick-out and the holder's gauge length are
//! typed; the gauge length is shown with its sum and an "Open holder" link
//! to the holder view; one check line says if the shank is in the holder's
//! clamping range, or names the holder that refuses it (`clamp_check`).
//! Provenance: our own group over `app::holder_library`; no HSMWorks
//! material involved.

use egui::Ui;

use camcraft_app::holder_library::{self, Clamp, HolderEntry};
use camcraft_app::units::{self, Unit};

use crate::state::{State, is_spun_kind};

/// The group's heading, and its AccessKit name.
pub(crate) const HEADING: &str = "Holder";
/// #4336: the read-only total, and the link to the holder view.
pub(crate) const GAUGE: &str = "Gauge length";
pub(crate) const OPEN_HOLDER: &str = "Open holder";
/// #4336: the first word of the clamping-range check line.
pub(crate) const FITS: &str = "Fits:";
pub(crate) const REFUSED: &str = "Refused by";
/// #3930: the folded body section's heading, and its AccessKit name.
pub(crate) const BODY: &str = "Body";

/// The section: the holder pick with its notes, then #3898: the tool's
/// component stack (the document's shared parts), then its body.
pub(super) fn draw(ui: &mut Ui, state: &mut State) {
    super::help::show(ui, super::help::ASSEMBLY_HELP);
    if !state.tool_ui.exists {
        if let Some(name) = &super::model::of(state).holder_name {
            super::super::layout::note(ui, format!("Machine default · {name}. Add the tool to change its holder."));
        } else {
            ui.label("Add the tool first, then choose its holder.");
        }
        return;
    }
    let u = state.units();
    if is_spun_kind(state.tool_ui.tool_kind()) {
        super::super::tool_holder_picker::holder_fields(ui, state, u);
        notes(ui, state, u);
    } else {
        ui.label("A turning tool takes no library holder: import its holder in the Body section, or build the tool from linked parts in the Component stack.");
    }
    super::stack::draw(ui, state);
    body(ui, state, u);
}

/// #3930: the folded Body section - the stand-in holder cylinder, then
/// the body import, its placement and its pieces. Each landing is the
/// command it was in the tool shape window (`SetToolBody`, its piece
/// commands), or the window's Apply for the two stand-in numbers.
fn body(ui: &mut Ui, state: &mut State, u: Unit) {
    super::super::layout::group_open(ui, BODY, None, false, |ui| {
        super::super::tool_settings_grid::holder(ui, state);
        super::super::tool_body_page::body_section(ui, state, (true, false), u);
    });
}

/// The total with its sum and the link, the clamping-range check, the
/// re-seed note, the mount warning and the refusal.
fn notes(ui: &mut Ui, state: &mut State, u: Unit) {
    let d = &state.tool_profile_ui;
    let Some(entry) = d.library.clone() else {
        return;
    };
    let (gauge, projection) = (d.gauge, d.projection);
    let l = |v: f64| format!("{} {}", short(v, u), u.suffix());
    super::super::layout::prop_row_hint(ui, GAUGE, "from the gauge line to the tool tip: the holder's gauge length plus the stick-out", |ui| {
        ui.label(l(gauge + projection))
    });
    let shank = state.tool_ui.shank_d;
    let resolved = holder_library::resolve(&entry, shank);
    let mut open = false;
    ui.weak(format!("= {} of the holder + {} stick-out.", l(gauge), l(projection)));
    // On its own line: beside the drawing the link would break in two.
    if let Ok(e) = &resolved {
        open = ui.link(format!("{OPEN_HOLDER} \"{}\"", e.name())).on_hover_text("show this holder in the Holders page; the draft stays").clicked();
    }
    let check = clamp_check(&entry, resolved.as_ref().map_err(ToString::to_string), shank, u);
    // The page shows the state words; each reason is a hover text (#6300).
    // A pick is no issue of the document, so no Issues row.
    let (mut refused, mut warned) = (false, false);
    match &check {
        Ok(text) => {
            ui.label(text);
        }
        Err(text) => {
            state.post_tool_reason(true, "clamp", text.clone());
            refused = true;
        }
    }
    // The mount is read out first: the posts below borrow the state again.
    let taper = resolved.as_ref().ok().and_then(|e| e.taper);
    let mount = taper.and_then(|_| super::holders::machine_taper(state));
    if let Some(taper) = taper
        && let Some(mount) = mount
        && !mount.eq_ignore_ascii_case(taper.name)
    {
        state.post_tool_reason(false, "taper", format!("This {} holder does not fit. The spindle takes {mount}.", taper.name));
        warned = true;
    }
    // The check line names a shank refusal; this names what else the one
    // Apply would refuse: it lands the numbers first, so the holder is judged
    // against the numbers of the draft (the cached preview model).
    let m = super::model::of(state);
    if let Some(err) = m.holder_err.clone().filter(|_| check.is_ok()) {
        state.post_tool_reason(true, "holder", format!("Apply refuses this holder: {err}"));
        refused = true;
    }
    if refused {
        super::super::issues_card::tool_library_reasons::word(ui, state, true, super::super::issues_card::tool_library_reasons::DRAFT_REFUSED);
    }
    if warned {
        super::super::issues_card::tool_library_reasons::word(ui, state, false, super::super::issues_card::tool_library_reasons::WARNING);
    }
    if open && let Ok(e) = resolved {
        state.open_holder_in_library(Some(&e.name()));
    }
}

/// #4336: the clamping-range check line of the holder `pick` for a shank
/// of `shank_d` (`resolved`: the entry the pick resolves to, or why it
/// does not). `Ok` says that the shank is in range; `Err` names the holder
/// that refuses it, with the library's own reason.
pub(crate) fn clamp_check(pick: &str, resolved: Result<&HolderEntry, String>, shank_d: f64, u: Unit) -> Result<String, String> {
    clamp_result(pick, resolved, shank_d).map(|clamp| clamp_text(clamp, shank_d, u))
}

pub(crate) fn clamp_result(
    pick: &str,
    resolved: Result<&HolderEntry, String>,
    shank_d: f64,
) -> Result<Clamp, String> {
    let e = resolved.map_err(|err| format!("{REFUSED} {pick}: {err}"))?;
    e.fits_shank(shank_d)
        .map_err(|err| format!("{REFUSED} {}: {err}", e.name()))?;
    Ok(e.clamp)
}

pub(crate) fn clamp_text(clamp: Clamp, shank_d: f64, u: Unit) -> String {
    let s = short(shank_d, u);
    match clamp {
        Clamp::DrillChuck { min_shank, max_shank, .. } => format!(
            "{FITS} round shank Ø{s} in drill chuck {} to {} {}.",
            short(min_shank, u), short(max_shank, u), u.suffix()
        ),
        Clamp::Er(er) => format!(
            "{FITS} the shank Ø{s} is in the clamping range {} to {} {} ({} collets).",
            short(er.min_bore, u),
            short(er.max_bore, u),
            u.suffix(),
            er.name
        ),
        Clamp::Weldon { bore, .. } | Clamp::Shrink { bore, .. } | Clamp::Hydraulic { bore, .. } => {
            format!("{FITS} the shank Ø{s} takes the Ø{} {} bore of the holder.", short(bore, u), u.suffix())
        }
    }
}

/// A length in the document's unit without trailing zeros ("10", "12.5").
pub(crate) fn short(v: f64, u: Unit) -> String {
    let s = units::len(v, u, 3);
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_owned() } else { s }
}
