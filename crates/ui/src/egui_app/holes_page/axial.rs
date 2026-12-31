//! Axial hole list rows shared by Drill and Bore Geometry tabs, split out of
//! `holes_page.rs` to keep both modules under 400 lines. Each row pairs the
//! hole's coordinates with a `"Remove N"` button (#6099: keyboard and
//! AccessKit equal path to modifier-click removal, matching `thread_page.rs`).
//!
//! Provenance: our own UI over the hole list model; no vendor material or text.

use super::super::fields::{Ui, Unit, list_row, small_button, units};

/// Draw one row per axial hole with a `"Remove N"` button; writes the 0-based
/// index into `remove_hole` when clicked.
pub(super) fn axial_hole_rows(
    ui: &mut Ui,
    u: Unit,
    holes: &[camcraft_app::drilling::Hole],
    remove_hole: &mut Option<usize>,
) {
    for (i, h) in holes.iter().enumerate() {
        let floor = if h.through {
            "through".to_owned()
        } else {
            format!("floor {}", units::len(h.floor_z, u, 3))
        };
        // The place and the depths on two lines: one line runs past the card.
        let place = format!("{}  X {}  Y {}  Ø{}", i + 1, units::len(h.xy.x, u, 3), units::len(h.xy.y, u, 3), units::len(2.0 * h.radius, u, 3));
        let depths = format!("entry {}  {floor}", units::len(h.entry_z, u, 3));
        ui.horizontal(|ui| {
            let r = list_row(ui, place.clone());
            // A screen reader reads the row as one.
            ui.ctx().accesskit_node_builder(r.id, |b| {
                b.set_label(format!("{place}  {depths}"));
                b.set_value(format!("{place}  {depths}"));
            });
            if small_button(ui, format!("Remove {}", i + 1)).clicked() {
                *remove_hole = Some(i);
            }
        });
        list_row(ui, egui::RichText::new(depths).weak());
    }
}
