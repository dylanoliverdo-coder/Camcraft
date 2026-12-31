//! The Heights tab's height editor (M1.5.4's From / Offset law, regrouped
//! for the user's 2026-11-06 review: "a flat stack ... no grouping and
//! ragged alignment"): each height is its own titled group - "Clearance
//! Z", "Top Z", ... - holding the From reference, the setup's work
//! offset (read-only, #329: program zero is the setup's, picked on the
//! Setups page) when the reference is one, and the Offset with the resolved Z as a
//! dimmed suffix, all on the shared property grid. Plus the two height
//! relationship notes (retract vs clearance, the corner), which stay
//! visible: they are consequences, not help.
//!
//! Provenance: our own port of the M-c height rows (the wording is
//! `crate::operations`' law); no vendor material consulted.

use egui::Ui;

use camcraft_app::operation::{Height, HeightReference, SrcRef};
use camcraft_app::units;
use camcraft_app::world::World;

use super::heights_row::{field_shift, height_number, radius_echo};
use crate::operations::{height_echo, offset_label};

use super::fields::{combo, num_rect};
use super::layout::{check_row, consequence, field_find, field_mark, group, group_id, hint, prop_row, readout, row_result};

/// Draft tilt for every height row in the current panel pass.
pub(super) const HEIGHT_TILT_ID: &str = "camcraft.height_tilt";

/// The edited source for From: Selection echoes (M11.3 A).
pub(super) const HEIGHT_SRC_ID: &str = "camcraft.height_src";

pub(super) fn op_src(ui: &Ui) -> Option<SrcRef> {
    ui.data(|d| d.get_temp(egui::Id::unique(HEIGHT_SRC_ID)))
}

pub(super) fn op_tilt(ui: &Ui) -> Option<camcraft_app::operation::Tilt> {
    ui.data(|d| d.get_temp::<Option<camcraft_app::operation::Tilt>>(egui::Id::unique(HEIGHT_TILT_ID)))
        .flatten()
}

/// One height as a titled group. `tag` scopes the widgets' egui ids: the
/// combos salt through `make_persistent_id`, which ignores position, so
/// five height editors in one panel would otherwise share one id per
/// combo (the duplicate-id badges the first S2 dump caught). Each call
/// site passes its section name.
pub(super) fn height_editor(
    ui: &mut Ui,
    title: &str,
    world: &flecs_ecs::prelude::World,
    setup: Option<&str>,
    h: &mut Height,
    tag: &str,
) {
    height_editor_as(ui, title, world, setup, h, tag, false);
}

/// The key that a refusal or a finding gives the height of `tag` (#6442):
/// the pages title one height in different words ("Clearance Z", "Clearance
/// (beam off)"), and the end of the tag is the same.
pub(super) fn height_field(tag: &str) -> Option<&'static str> {
    use camcraft_app::machining2d::GenError;
    match tag.rsplit('.').next() {
        Some("clearance") => Some(GenError::CLEARANCE_FIELD),
        Some("retract") => Some(GenError::RETRACT_FIELD),
        Some("bottom") => Some(GenError::BOTTOM_FIELD),
        Some("top") => Some(field_mark::TOP),
        Some("cut") => Some(field_mark::CUT),
        _ => None,
    }
}

/// #6442: an issue that names this height opens its group, also one that
/// the user folded, and scrolls to it. It writes no value.
fn reveal(ui: &mut Ui, title: &str, tag: &str) {
    if height_field(tag).is_some_and(|key| field_find::take(ui.ctx(), key)) {
        let id = group_id(ui, title);
        ui.data_mut(|d| d.insert_persisted(id, true));
        ui.scroll_to_cursor(Some(egui::Align::Center));
    }
}

/// [`height_editor`] for a height that is a ball-center RADIUS about the
/// rotation axis (Rotary Flow, Rotary Guided; #8034): the echo says R.
pub(super) fn radius_editor(
    ui: &mut Ui,
    title: &str,
    world: &World,
    setup: Option<&str>,
    h: &mut Height,
    tag: &str,
) {
    height_editor_as(ui, title, world, setup, h, tag, true);
}

fn height_editor_as(
    ui: &mut Ui,
    title: &str,
    world: &World,
    setup: Option<&str>,
    h: &mut Height,
    tag: &str,
    radius: bool,
) {
    ui.push_id(tag, |ui| {
        reveal(ui, title, tag);
        let rows: (Echo, Shift) = if radius { (radius_echo, |_, _, _, _| 0.0) } else { (height_echo, field_shift) };
        group(ui, title, None, |ui| height_rows(ui, world, setup, h, tag, rows));
    });
}

/// What a height row prints for its resolved value ([`height_echo`] or
/// [`radius_echo`]).
type Echo = fn(&World, Option<&str>, Option<&SrcRef>, Option<camcraft_app::operation::Tilt>, &Height) -> String;

/// What the field of a height row subtracts from the stored number
/// ([`field_shift`]; a radius has no work zero).
type Shift = fn(&World, Option<&str>, Option<camcraft_app::operation::Tilt>, &Height) -> f64;

/// The retract-vs-clearance note under the Heights rows, resolved through
/// the edited op's own source (the same frame-temp the echo reads), so a
/// Selection-referenced height speaks too (M11.3 A owed item).
pub(super) fn retract_note(
    ui: &mut Ui,
    world: &flecs_ecs::prelude::World,
    setup: Option<&str>,
    retract: &Height,
    clearance: &Height,
) {
    let src = op_src(ui);
    if let Some(note) = crate::operations::retract_note(world, setup, src.as_ref(), op_tilt(ui), retract, clearance) {
        consequence(ui, &note);
    }
}

pub(super) fn corner_note(ui: &mut Ui, world: &flecs_ecs::prelude::World, setup: Option<&str>, top: &Height, drop: f64) {
    let src = op_src(ui);
    consequence(ui, &crate::operations::corner_note(world, setup, src.as_ref(), op_tilt(ui), top, drop));
}

/// The Heights tab's group for the cut's levels - the retract plane's
/// hop, the depth staging, the stepdown (user review 2026-11-06: the
/// loose rows under the heights get a titled home).
pub(super) const LEVELS: &str = "Levels";

/// The optional retract plane, inside the Levels group: off, every link
/// climbs to Clearance Z; on, links hop at a Retract Z (seeded 1 above
/// Top Z) with the retract-vs-clearance note under it.
pub(super) fn retract_hop(
    ui: &mut Ui,
    world: &flecs_ecs::prelude::World,
    setup: Option<&str>,
    retract_z: &mut Option<Height>,
    top_z: &Height,
    clearance_z: &Height,
    tag: &str,
) {
    retract_hop_with(ui, world, setup, retract_z, top_z, clearance_z, tag, false);
}

/// [`retract_hop`] with the kind's Clearance radius state (#8034): with the
/// radius on, the links ride the radii, so the note that compares the hop
/// with Clearance Z (and the hint that names it) would describe a plane the
/// links do not use; both give way.
#[allow(clippy::too_many_arguments)] // one row's flat read
pub(super) fn retract_hop_with(
    ui: &mut Ui,
    world: &World,
    setup: Option<&str>,
    retract_z: &mut Option<Height>,
    top_z: &Height,
    clearance_z: &Height,
    tag: &str,
    clearance_radius: bool,
) {
    let mut hop = retract_z.is_some();
    if check_row(ui, "Hop below clearance", &mut hop).changed() {
        *retract_z = if hop { Some(Height::of(top_z.reference, top_z.offset + 1.0)) } else { None };
    }
    if clearance_radius {
        hint(ui, "the retract plane: on, links hop at Retract Z. A Clearance radius is on: the links ride its cylinder (see the radius rows below)");
    } else {
        hint(ui, "the retract plane: on, links hop at Retract Z; off, every link climbs to Clearance Z");
    }
    if let Some(r) = retract_z {
        height_editor(ui, "Retract Z", world, setup, r, tag);
        if !clearance_radius {
            retract_note(ui, world, setup, r, clearance_z);
        }
    }
}

/// The rotary kinds' radial hop (#2827 review of #4005): a cylinder, not
/// a plane. Off, every link opens to the clearance radius; on, links hop
/// at a Retract radius about the rotation axis, seeded 1 mm INSIDE the
/// clearance radius - a hop must sit at or below clearance, never above
/// it (the plane control's top-plus-one seed would read as a larger
/// radius, an above-clearance cylinder).
pub(super) fn retract_radius_hop(
    ui: &mut Ui,
    world: &flecs_ecs::prelude::World,
    setup: Option<&str>,
    retract_z: &mut Option<Height>,
    clearance_z: &Height,
    tag: &str,
) {
    let mut hop = retract_z.is_some();
    if check_row(ui, "Hop below clearance", &mut hop).changed() {
        *retract_z = if hop {
            Some(Height::of(clearance_z.reference, clearance_z.offset - 1.0))
        } else {
            None
        };
    }
    hint(ui, "the retract cylinder: on, the links hop at the Retract radius about the rotation axis; off, every link opens to the clearance radius");
    if let Some(r) = retract_z {
        radius_editor(ui, "Retract radius", world, setup, r, tag);
    }
}

/// Whether a height editor's tag names a floor - the last level, the cut
/// plane, the facing or parting plane - so "Selection" there measures from
/// the selection's LOWEST Z; every other height from its highest.
pub(super) fn height_tag_is_bottom(tag: &str) -> bool {
    [".bottom", ".cut", ".face", ".plane"].iter().any(|s| tag.ends_with(s))
}

/// Set `h`'s reference from the From combo's index `idx` (both height row
/// forms call it). The selection IS the plane (user hand test
/// 2026-11-06): a floor switched to Selection sits on the picked face.
/// Carrying the old reference's offset over (Bottom of stock +18.7 ->
/// selection bottom +18.7) put the floor 18.7 above a face at Z -5.
pub(super) fn set_reference(h: &mut Height, idx: usize, bottom: bool) {
    h.reference = match idx {
        0 => HeightReference::Fixed,
        1 => HeightReference::TopOfStock,
        2 => HeightReference::BottomOfStock,
        3 => HeightReference::TopOfModel,
        4 => HeightReference::BottomOfModel,
        5 => HeightReference::WorkOffset,
        _ => HeightReference::selection_for(bottom),
    };
    if h.reference.is_selection() {
        h.offset = 0.0;
    }
}

/// Where the read-only work-offset row points the user (#329).
pub(crate) const SETUP_OFFSET_HINT: &str =
    "program zero is the setup's WCS: its work offset (named by the setup's post) is set in the Work zero group of the setup's page";

/// The read-only work-offset row's text: the setup's resolved word, and
/// where it is set.
pub(crate) fn setup_offset_text(world: &flecs_ecs::prelude::World, setup: Option<&str>) -> String {
    let word = camcraft_app::setup::wcs_name(world, setup);
    match camcraft_app::setup::effective(world, setup) {
        Some(s) => format!("WCS ({word})  (from setup {s})"),
        None => format!("WCS ({word})"),
    }
}

fn height_rows(ui: &mut Ui, world: &flecs_ecs::prelude::World, setup: Option<&str>, h: &mut Height, tag: &str, (echo_of, shift_of): (Echo, Shift)) {
    let u = units::of(world);
    let src = op_src(ui);
    let mut idx = h.reference.kind_index().min(HeightReference::KIND_LABELS.len() - 1);
    let before = idx;
    prop_row(ui, "From", |ui| combo(ui, "h_kind", &mut idx, &HeightReference::KIND_LABELS));
    if idx != before {
        set_reference(h, idx, height_tag_is_bottom(tag));
    }
    if matches!(h.reference, HeightReference::WorkOffset) {
        // #329: no slot choice here - the setup's offset, read-only.
        prop_row(ui, "Work offset", |ui| {
            readout(ui, setup_offset_text(world, setup))
                .on_hover_text(SETUP_OFFSET_HINT);
        });
    }
    // Both strings are operations.rs's law (the retired imgui height row
    // said the same words); the page only lays them out: the box in the row,
    // and the resolved Z under it, whole. Beside the box it had room for
    // "(= Z +2..." only.
    let tilt = op_tilt(ui);
    let echo = echo_of(world, setup, src.as_ref(), tilt, h);
    prop_row(ui, offset_label(h.reference), |ui| {
        let shift = shift_of(world, setup, tilt, h);
        let field = height_number(ui, u, &mut h.offset, shift, |ui, v| num_rect(ui, u, v));
        if let Some(key) = height_field(tag) {
            field_mark::paint(ui, key, field);
        }
    });
    row_result(ui, &echo, ui.visuals().weak_text_color(), ECHO_W);
}

/// The width of the line under a height's field: "(= Z +25.000 in G54)".
const ECHO_W: f32 = 150.0;

/// The Z rows and the Levels group of Rotary Contour's and Rotary Parallel's
/// Heights tab (#8034). Beside a Clearance radius, Clearance Z keeps its row
/// with a note: the radius sets the rapids and links, but a Clearance Z that
/// does not clear the work still moves the planner's stations (measured in
/// `rotary_height_rows_8034`), so the row is never hidden here. Rotary Offset
/// reads Clearance Z in no case and hides the row (`rotary_page`).
pub(super) fn rotary_z_rows(
    ui: &mut Ui,
    world: &World,
    setup: Option<&str>,
    clearance_radius: bool,
    (clearance_z, retract_z, top_z, bottom_z): (&mut Height, &mut Option<Height>, &mut Height, &mut Height),
) {
    height_editor(ui, "Clearance Z", world, setup, clearance_z, "rotary.clearance");
    if clearance_radius {
        consequence(ui, "a Clearance radius is on and sets the rapids and links. Keep this height above the work: a value below it can change the program");
    }
    height_editor(ui, "Top Z", world, setup, top_z, "rotary.top");
    height_editor(ui, "Bottom Z", world, setup, bottom_z, "rotary.bottom");
    hint(ui, "the world planes map onto stations along the fitted axis - Top where the run starts, Bottom where it ends");
    group(ui, LEVELS, None, |ui| {
        retract_hop_with(ui, world, setup, retract_z, top_z, clearance_z, "rotary.retract", clearance_radius);
    });
}

/// Whether `h` resolves for the open operation (its setup and source), the
/// way generation resolves it. Rotary Offset hides Clearance Z beside a
/// Clearance radius only while this holds: generation still resolves the
/// height and refuses by its name when it does not, so the row it names
/// stays on the page (#8034).
pub(super) fn height_resolves(ui: &Ui, world: &World, setup: Option<&str>, h: &Height) -> bool {
    camcraft_app::operation::resolve_height(world, setup, op_src(ui).as_ref(), *h).is_some()
}

#[path = "heights_radial.rs"]
mod radial;
pub(super) use radial::{radial_row, radial_rows};

#[cfg(test)]
mod offset_hint_tests {
    use super::SETUP_OFFSET_HINT;

    /// #876: the hint names the place that really draws the work-offset
    /// dropdown (the Work zero group of the Setup home), and uses plain
    /// words - no RS-274 "word" or "G-word" jargon.
    #[test]
    fn offset_hint_names_the_real_pages_in_plain_words() {
        assert!(SETUP_OFFSET_HINT.contains("Work zero group"), "{SETUP_OFFSET_HINT}");
        assert!(SETUP_OFFSET_HINT.contains("work offset (named by the setup's post)"), "{SETUP_OFFSET_HINT}");
        // #931: the post names the offsets - no fixed G54-G59 range.
        assert!(!SETUP_OFFSET_HINT.contains("G54"), "{SETUP_OFFSET_HINT}");
        assert!(!SETUP_OFFSET_HINT.contains("word"), "{SETUP_OFFSET_HINT}");
    }
}
