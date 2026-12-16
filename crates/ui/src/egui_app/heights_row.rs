//! The compact height row of a plan-B operation page (#5502): one row per
//! height - label, reference dropdown, offset - and a result line under
//! it that states the height in the setup's work offset ("= Z 10.000 mm
//! in G54"). A work offset is claimed only where the program Z is plain
//! world Z minus the WCS origin Z: an upright WCS, no Z flip, no part
//! held in the spindle, a mill. Anywhere else the line says world Z and
//! that it claims no work offset - a fallback, never a guess.
//!
//! Provenance: our own code over the height law of `crate::operations`
//! and the post's work-offset context (`posting::wcs_context`); no
//! HSMWorks material involved.

use egui::Ui;
use flecs_ecs::prelude::World;

use camcraft_app::machine::Kind;
use camcraft_app::operation::{self, Height, HeightReference, SrcRef, Tilt};
use camcraft_app::{model, part_in_spindle, posting, setup, setup_align, setup_wcs_flip, units};

use super::fields::{combo, num_narrow};
use super::heights_page::{SETUP_OFFSET_HINT, height_tag_is_bottom, op_src, op_tilt, set_reference, setup_offset_text};
use super::layout::{prop_row_wide, row_result};

/// Width of the reference dropdown and of the offset field together,
/// with the gap between them.
const CTRL_W: f32 = 96.0 + 62.0 + 8.0;

/// How a height's result line reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reading {
    /// "= Z {v} in {offset}": the program Z in the setup's work offset.
    Claim,
    /// "= {v} along tool axis": a tilted operation.
    Axis,
    /// "world Z {v} (no work offset claim ...)": the claim is not allowed.
    World,
    /// "unresolved: {reason}".
    Unresolved,
}

/// One height's result line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct HeightResult {
    pub text: String,
    pub reading: Reading,
}

/// The text of a world-Z reading where no work offset may be claimed.
pub(super) const NO_CLAIM: &str = "no work offset claim: the WCS is turned, flipped or part-in-spindle";

/// The program Z of the world Z `z_world` in the work offset of `setup`,
/// or `None` where no work offset may be claimed: the setup's WCS is
/// turned or flipped in Z, the setup holds the part in the spindle (each
/// operation then posts at its tool's table-station offset), or its work
/// is not judged as a mill's. With no WCS placed, the post writes the
/// origin as 0, and so does this.
#[must_use]
pub(super) fn program_z(world: &World, setup: Option<&str>, z_world: f64) -> Option<f64> {
    let upright = setup::wcs_entity(world, setup)
        .and_then(|e| model::transform_of(world, &e))
        .is_none_or(|t| setup_align::is_identity_rot(t.rot));
    let flipped = setup_wcs_flip::of_setup(world, setup)[2];
    let in_spindle = part_in_spindle::active(world, setup);
    let mill = part_in_spindle::work_kind(world, setup) == Kind::Mill;
    let z = z_world - posting::wcs_context(world, setup).1[2];
    (upright && !flipped && !in_spindle && mill && z.is_finite()).then_some(z)
}

/// The result line of the height `h` (pure; the tests read it). The same
/// resolve as the row echo (`operations::height_echo`).
#[must_use]
pub(super) fn result(world: &World, setup: Option<&str>, src: Option<&SrcRef>, tilt: Option<Tilt>, h: &Height) -> HeightResult {
    let u = units::of(world);
    let unresolved = |reason: String| HeightResult { text: format!("unresolved: {reason}"), reading: Reading::Unresolved };
    let frame = match operation::OpFrame::new(setup.map(str::to_owned), tilt).checked_frame() {
        Ok(frame) => frame,
        Err(camcraft_app::machining2d::GenError::Invalid(message)) => return unresolved(message),
        Err(other) => return unresolved(other.to_string()),
    };
    match crate::height_memo::height(world, setup, src, tilt, *h) {
        Ok(z) => match frame.filter(|f| !f.is_upright()) {
            Some(f) => HeightResult { text: format!("= {} along tool axis", units::len(z - f.origin.z, u, 3)), reading: Reading::Axis },
            None => match program_z(world, setup, z) {
                Some(p) => HeightResult {
                    text: format!("= Z {} in {}", units::len(p, u, 3), setup::wcs_name(world, setup)),
                    reading: Reading::Claim,
                },
                None => HeightResult { text: format!("world Z {} ({NO_CLAIM})", units::len(z, u, 3)), reading: Reading::World },
            },
        },
        Err(reason) => unresolved(reason.to_owned()),
    }
}

/// One height as a compact row: `label` | reference | offset, the result
/// line under it. `hover` rides the label (Retract: "between passes").
/// `tag` scopes the widgets' ids, as `height_editor`'s does.
pub(super) fn height_row(
    ui: &mut Ui,
    label: &str,
    hover: Option<&str>,
    (world, session): (&World, &camcraft_app::prefs::SessionPrefs),
    setup: Option<&str>,
    h: &mut Height,
    tag: &str,
) {
    let u = units::of(world);
    let src = op_src(ui);
    let tilt = op_tilt(ui);
    ui.push_id(tag, |ui| {
        let mut idx = h.reference.kind_index().min(HeightReference::KIND_LABELS.len().saturating_sub(1));
        let before = idx;
        prop_row_wide(ui, label, CTRL_W, |ui| {
            // Left to right (#5962): the reference, then its offset.
            combo(ui, "h_kind", &mut idx, &HeightReference::KIND_LABELS)
                .on_hover_text(format!("{} - {SETUP_OFFSET_HINT}", setup_offset_text(world, setup)));
            num_narrow(ui, u, &mut h.offset);
        });
        if let Some(text) = hover {
            super::layout::hint(ui, text);
        }
        if idx != before {
            set_reference(h, idx, height_tag_is_bottom(tag));
        }
        let r = result(world, setup, src.as_ref(), tilt, h);
        let inks = super::colorvision::text_inks(ui, session);
        let ink = match r.reading {
            Reading::Unresolved => inks.warn,
            Reading::World => ui.visuals().weak_text_color(),
            Reading::Claim | Reading::Axis => ui.visuals().text_color(),
        };
        row_result(ui, &r.text, ink, CTRL_W);
    });
}

/// The text a folded Heights group shows for one height, and how it reads:
/// the program Z where a claim is allowed (`Claim`), the value along the
/// tool axis for a tilted operation (`Axis`, as the open row), else world Z
/// (`World`), `?` when unresolved (`Unresolved`).
#[must_use]
pub(super) fn summary_z(world: &World, setup: Option<&str>, src: Option<&SrcRef>, tilt: Option<Tilt>, h: &Height) -> (String, Reading) {
    let u = units::of(world);
    let tilted = operation::OpFrame::new(setup.map(str::to_owned), tilt).checked_frame().ok().flatten().filter(|f| !f.is_upright());
    match crate::height_memo::height(world, setup, src, tilt, *h) {
        Ok(z) => match tilted {
            Some(f) => (units::len(z - f.origin.z, u, 3), Reading::Axis),
            None => match program_z(world, setup, z) {
                Some(p) => (units::len(p, u, 3), Reading::Claim),
                None => (units::len(z, u, 3), Reading::World),
            },
        },
        Err(_) => ("?".to_owned(), Reading::Unresolved),
    }
}

/// The cut span of a pocket, as its draft holds it (#6369).
#[derive(Clone, Copy)]
pub(super) struct Levels<'a> {
    pub top: &'a Height,
    pub floor: &'a Height,
    pub floor_stock: f64,
    pub stepdown: f64,
}

/// One line for a pocket's cut span (#6369): the top, the floor and the
/// largest depth of one pass, side by side, each as the readout of its row
/// (`summary_z`). A step that is not a positive finite number reads "not
/// set": the generator refuses it by name on Apply, the line never hides it.
#[must_use]
pub(super) fn levels_line(world: &World, setup: Option<&str>, src: Option<&SrcRef>, tilt: Option<Tilt>, levels: &Levels<'_>) -> String {
    let Levels { top, floor, floor_stock, stepdown } = *levels;
    let u = units::of(world);
    let (t, rt) = summary_z(world, setup, src, tilt, top);
    let (f, rf) = summary_z(world, setup, src, tilt, floor);
    let step = if stepdown.is_finite() && stepdown > 0.0 { units::len(stepdown, u, 3) } else { "not set".to_owned() };
    // The path cuts to the floor plus the floor allowance (`floor_stock`),
    // so the allowance is named beside the floor, never folded away.
    let allow = if floor_stock.is_finite() && floor_stock != 0.0 {
        format!(" ({} floor stock)", units::len_signed(floor_stock, u, 3))
    } else if floor_stock.is_finite() {
        String::new()
    } else {
        " (floor stock not finite)".to_owned()
    };
    let tail = if rt == Reading::World || rf == Reading::World {
        " (world Z)"
    } else if rt == Reading::Axis || rf == Reading::Axis {
        " (tool axis)"
    } else {
        ""
    };
    format!("Top {t} \u{b7} Floor {f}{allow} \u{b7} Max depth per pass {step}{tail}")
}

/// [`levels_line`] as a row of the open page: reads the edited source and
/// tilt as the height rows do.
pub(super) fn levels_readout(ui: &mut Ui, world: &World, setup: Option<&str>, levels: &Levels<'_>) {
    let text = levels_line(world, setup, op_src(ui).as_ref(), op_tilt(ui), levels);
    ui.add(egui::Label::new(text).wrap().selectable(false));
}

#[cfg(test)]
#[path = "heights_row_tests.rs"]
mod tests;
