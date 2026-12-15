//! The operation page's section tab bar: the specced named sections
//! (ROADMAP M1.4: "tabs and named sections (geometry, heights, passes,
//! leads and links, feeds) instead of long stacks"), which kinds have
//! which, and the strip that switches between them.
//!
//! M9.1 B folded the tabs into one stacked pane; user feedback reversed
//! that ("everything is just a lot to scroll thru - no organization"), so
//! the bar is back in its M1.4 shape: one tab per section the kind has
//! fields for (no dead tabs), each field on its own tab only, in its
//! within-section order. The open tab is `State::op_tab` - transient view
//! state, never a command, never saved: a click queues nothing.
//!
//! The mapping is by section, not by field: `pages::params_fields` guards
//! every field with the section it belongs to, so a field added under an
//! existing guard lands on that tab with no edit here. `has_section` only
//! answers which tabs a kind shows, and the registry-wide drift guard in
//! `tests.rs` renders every kind's every section to prove the answer
//! matches what the guards actually draw (both directions).
//!
//! Provenance: our own code (the M1.4 tab bar, restored from our git
//! history); no HSMWorks material involved.

use egui::{CornerRadius, Stroke, Ui, Vec2};

use camcraft_app::operation::OpType;

use super::theme::{Tokens, clamp};

/// The section names in tab-bar order. The guard indices in
/// `pages::params_fields` are these same numbers - one placement law,
/// table and guards read each other.
pub(crate) const SECTIONS: [&str; 6] = ["Geometry", "Heights", "Passes", "Lead in / Lead out", "Feeds", "Machine"];
pub(crate) const SEC_GEO: usize = 0;
pub(super) const SEC_HEIGHTS: usize = 1;
pub(super) const SEC_PASSES: usize = 2;
pub(crate) const SEC_LEADS: usize = 3;
pub(super) const SEC_FEEDS: usize = 4;
pub(super) const SEC_MACHINE: usize = 5;
/// A plan-B fold group (#5502), not in `SECTIONS`: no tab and no icon.
/// The Contour page's "Accuracy and output" group (Tolerance, Cutter
/// compensation) is guarded by it.
pub(crate) const SEC_ACCURACY: usize = 6;

/// Which sections an operation kind actually has fields (or the pick law)
/// for: Geometry/Heights/Feeds always; Passes except the single-pass rides
/// (Trace and its engrave twin, the chamfer whose floor is derived from
/// width and angle, the deburr's one edge - none has a stepover or a leave
/// to show); Lead in / Lead out (M11.2, the user's "as is common in most
/// CAM packages") on every level-ladder kind - the entry, the descent
/// between levels and the links live there, with the contour's lead moves
/// and tabs; Machine only Part - the bar feeder's signals are the one
/// lifecycle group no cutting tab names (M5.2 G.2). The tab bar shows
/// exactly these: no dead tabs.
pub(crate) fn has_section(kind: OpType, s: usize) -> bool {
    match s {
        SEC_GEO | SEC_HEIGHTS => true,
        // A wire cut states no feed (#532): the control's generator
        // sets the rate, so the kind has no Feeds tab.
        SEC_FEEDS => kind != OpType::WireContour,
        SEC_PASSES => {
            !matches!(
                kind,
                // #4587: a mark has no pass to step.
                OpType::Trace | OpType::Engrave | OpType::Chamfer2D | OpType::Deburr | OpType::CenterPunch
            )
        }
        SEC_LEADS => matches!(
            kind,
            OpType::Contour
                | OpType::Pocket
                | OpType::Adaptive2D
                | OpType::Offset2D
                | OpType::Circular
                | OpType::Slot
                | OpType::TrochoidalSlot
                | OpType::Bore
                | OpType::Pocket3D
                | OpType::RotaryOffset
                | OpType::MultiAxisRough
                // The torch's arc leads (#670).
                | OpType::PlasmaProfile
                // The jet's leads (#1883).
                | OpType::WaterjetProfile
                // The beam's leads (#4081).
                | OpType::LaserProfile
        ),
        // The probe's result action - set a work offset or stop for
        // the operator - is a machine-side act like the feeder's (#108).
        SEC_MACHINE => matches!(kind, OpType::Part | OpType::Probe),
        SEC_ACCURACY => crate::op_groups::plan_b(kind),
        _ => false,
    }
}

/// The tab that shows for `kind` when `want` was the last one opened: the
/// same section if this kind has it (switching Contour to Pocket keeps
/// Heights open), otherwise the first tab. Reselecting the same operation
/// never reaches the fallback - its kind has the tab it showed.
pub(crate) fn resolve_tab(kind: OpType, want: usize) -> usize {
    if want < SECTIONS.len() && has_section(kind, want) {
        want
    } else {
        SEC_GEO
    }
}

/// Draw the strip for `kind` and return the section to show this frame.
/// `open` is the remembered tab (`State::op_tab`); it is rewritten to the
/// resolved tab, and to the clicked one on a click - navigation only, the
/// caller queues nothing for it.
///
/// Look: wrapped, not one row - the properties pane is ~22% wide and the
/// full names overflow it (an off-pane tab would take clicks meant for the
/// viewport, M1.4's pane-width law). The open tab wears the accent fill
/// with its on-fill text and sits on an accent rule; the rest are the
/// theme's plain buttons, hover included.
/// The glyph of one section tab, in `SECTIONS` index order. Exhaustive
/// on purpose: every index the tab bar can show names its own `sec-*`
/// master (the `op_icon_table` law, applied to the tab bar).
pub(super) fn sec_icon(i: usize) -> crate::egui_app::icons::Icon {
    use crate::egui_app::icons::Icon;
    match i {
        0 => Icon::SecGeometry,
        1 => Icon::SecHeights,
        2 => Icon::SecPasses,
        3 => Icon::SecLeads,
        4 => Icon::SecFeeds,
        _ => Icon::SecMachine,
    }
}

/// The face and ink of a label on the accent fill (#659): `on_accent`
/// in the kit's semibold label face. On `Tokens::accent_fill` it reads the
/// 4.5:1 body tier (#5546). Where the semibold family is not bound (a
/// context without the theme's fonts) the label stays regular, and its ink
/// is `contrast::on_fill` of that fill. Pinned by `accent_tests`.
pub(super) fn accent_label(ctx: &egui::Context, pal: &Tokens, size: f32) -> (egui::FontId, egui::Color32) {
    let semibold = egui::FontFamily::Name(solidcraft_ui_kit::type_face::SEMIBOLD_FAMILY.into());
    if ctx.fonts(|f| f.definitions().families.contains_key(&semibold)) {
        (egui::FontId::new(size, semibold), super::theme::on_accent(pal))
    } else {
        (egui::FontId::proportional(size), super::contrast::on_fill(pal.accent_fill()))
    }
}

pub(super) fn tab_bar(ui: &mut Ui, kind: OpType, open: &mut usize, pal: &Tokens) -> usize {
    let icon_px = clamp::range(pal.op_tab_icon_px, clamp::GLYPH);
    let pad_x = clamp::range(pal.op_tab_pad_x, clamp::SPACING);
    let icon_gap = clamp::range(pal.op_tab_icon_gap, clamp::SPACING);
    let tab_h = clamp::range(pal.op_tab_h, clamp::CONTROL_H);
    let tab_gap = clamp::range(pal.op_tab_gap, clamp::SPACING);
    let bottom_gap = clamp::range(pal.op_tab_bottom_gap, clamp::RIBBON_GAP);
    let font_px = clamp::range(pal.font_op_tab, clamp::FONT);
    let stroke_w = clamp::range(pal.highlight_stroke_px, clamp::STROKE);
    let r = pal.op_tab_radius.min(clamp::RADIUS);
    let radius = CornerRadius { nw: r, ne: r, sw: 0, se: 0 };
    let mut tab = resolve_tab(kind, *open);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = tab_gap;
        for (i, name) in SECTIONS.iter().enumerate() {
            if !has_section(kind, i) {
                continue;
            }
            let sel = tab == i;
            let (font, ink) = if sel {
                accent_label(ui.ctx(), pal, font_px)
            } else {
                (egui::FontId::proportional(font_px), ui.visuals().text_color())
            };
            let galley = ui.ctx().fonts_mut(|f| f.layout_no_wrap((*name).to_owned(), font.clone(), ink));
            let w = pad_x + icon_px + icon_gap + galley.size().x + pad_x;
            let size = Vec2::new(w, tab_h);
            let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
            let painter = ui.painter();
            if sel {
                painter.rect_filled(rect, radius, pal.accent_fill());
                painter.rect_stroke(
                    rect,
                    radius,
                    egui::Stroke::new((stroke_w * 0.5).max(0.5), pal.accent_hover),
                    egui::StrokeKind::Outside,
                );
            } else if resp.hovered() {
                painter.rect_filled(rect, radius, pal.field_hover);
            }
            if let Some(set) = crate::egui_app::icons::IconSet::from_ctx(ui.ctx())
                && let Some(tex) = set.texture(sec_icon(i))
            {
                let icon_rect = egui::Rect::from_center_size(
                    egui::Pos2::new(rect.left() + pad_x + icon_px * 0.5, rect.center().y),
                    Vec2::splat(icon_px),
                );
                painter.image(
                    tex.id(),
                    icon_rect,
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                    ink,
                );
            }
            painter.galley(
                egui::Pos2::new(rect.left() + pad_x + icon_px + icon_gap, rect.center().y - galley.size().y * 0.5),
                galley,
                ink,
            );
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, *name));
            if resp.clicked() {
                tab = i;
            }
        }
    });
    let rule = ui.available_rect_before_wrap();
    let y = rule.top();
    ui.painter().hline(rule.x_range(), y, Stroke::new(stroke_w, pal.accent));
    ui.add_space(bottom_gap);
    *open = tab;
    tab
}

#[cfg(test)]
mod accent_tests;
