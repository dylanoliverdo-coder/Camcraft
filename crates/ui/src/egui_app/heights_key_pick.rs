//! #6367 slice 1 (the UI audit of 10 December 2026): the heights key shows
//! the picked face beside the Cut row, so the active selection and the cut
//! reference are read side by side. A Face whose Cut Z reads the stock top
//! while the picked face stands lower showed only "Cut Z +17.000 mm"; the
//! key now adds "Picked face Z +15.000 mm (2.00 mm under the stock top)",
//! or why the pick names no finish plane and what to pick instead.
//!
//! View only: it reads [`camcraft_app::operation::face_plane`] over the
//! draft and changes no height.
//!
//! Provenance: our own design (issue #6367); no vendor material.

use camcraft_app::operation::face_plane::{self as fp, finish_plane};
use camcraft_app::operation::{OpParams, SrcRef};

use super::Row;
use crate::state::State;

/// The row's name.
pub(crate) const PICKED_FACE: &str = "Picked face";
/// The row's line colour: the viewport's pick ink, as the row names the
/// picked face (it marks no plane the scene draws).
pub(crate) const RGB: [f32; 3] = crate::egui_app::theme::LineInks::DARK_GROUND.pick;

/// The picked-face row of the open Face, or None: not a Face, a Face
/// over its whole source, or a pick list that is empty. `value` writes a setup Z as the
/// key's other rows do.
pub(crate) fn row(state: &State, setup: Option<&str>, value: impl Fn(f64) -> String) -> Option<Row> {
    let params = &state.op_ui.params;
    // An empty pick list names nothing yet: no row, as for a whole source.
    if !matches!(params, OpParams::Face { .. }) || state.op_ui.src_kind != 2 || state.op_ui.geo.is_empty() {
        return None;
    }
    let src = SrcRef::Selection(state.op_ui.geo.clone());
    let text = match finish_plane(&state.world, setup, &src, params) {
        Ok(plane) => {
            let mut v = value(plane.face_z);
            if let Some(removal) = plane.removal {
                let u = state.units();
                v.push_str(&format!(" ({} {} under the stock top)", camcraft_app::units::len(removal, u, 2), u.suffix()));
            }
            v
        }
        Err(why) => short(&why).to_owned(),
    };
    Some(Row { rgb: RGB, name: PICKED_FACE.to_owned(), value: text })
}

/// A refusal in the words of a key row: the cause, then in parentheses what
/// to pick instead. The full reason is in the data
/// ([`fp::finish_plane`]); no page shows it, so each cause has its own words
/// here. In a narrow view the card can drop the part in parentheses.
#[must_use]
pub(crate) fn short(why: &str) -> &'static str {
    match why {
        fp::SLOPING => "not level (no plane - pick a level face)",
        fp::FACES_DOWN => "faces down (no plane - pick a face that faces up)",
        fp::EDGE_PICK => "an edge (no plane - pick a flat face)",
        fp::VERTEX_PICK => "a vertex (no plane - pick a flat face)",
        fp::CURVED_PICK => "curved face (no plane - pick a flat face)",
        fp::SKETCH_PICK => "a sketch (no plane - pick a flat face of a model)",
        fp::NOT_PLANAR => "faulty face (no plane - pick a flat face)",
        fp::GONE => "not in the model (no plane - pick it again)",
        fp::OPEN_BODY => "open body (no plane - pick a face of a closed body)",
        fp::INSIDE_OUT_BODY => "inside-out body (no plane - pick a face of another body)",
        fp::NON_MANIFOLD_BODY => "non-manifold body (no plane - pick a face of another body)",
        fp::MIXED_BODY => "mixed facet sides (no plane - pick a face of another body)",
        fp::NO_VOLUME_BODY => "no volume (no plane - pick a face of a solid body)",
        fp::ABOVE_STOCK => "above the stock (no plane - pick a face in the stock)",
        fp::BELOW_STOCK => "below the stock (no plane - pick a face in the stock)",
        fp::OUTSIDE_STOCK => "outside the stock (no plane - pick a face in the stock)",
        fp::TILTED => "tilted operation (no plane while it is tilted)",
        w if w.starts_with(fp::SEVERAL_LEVELS) => "several heights (no plane - pick faces at one height)",
        _ => "no plane (pick a level face that faces up)",
    }
}

#[cfg(test)]
#[path = "heights_key_pick_tests.rs"]
pub(crate) mod tests;
