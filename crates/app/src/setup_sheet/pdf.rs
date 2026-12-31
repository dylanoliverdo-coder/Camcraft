//! The setup sheet as a PDF (#5911): one section for each setup, the text
//! sheet as it is, then the optional steps for a new operator. The text
//! export is not changed.
//! The bytes come from the text PDF writer of `camcraft-post`
//! (`camcraft_post::text_pdf`); this file only reads the document.
//! Provenance: our own layout over `setup_sheet::render_all`.

use flecs_ecs::prelude::World;

use super::{render_all, steps::render_steps};
use crate::setup;

/// The PDF bytes of the document's setup sheets. `detailed_steps` adds the
/// numbered steps of each setup; a setup whose data supports no step gets
/// none.
#[must_use]
pub fn render_pdf(world: &World, detailed_steps: bool) -> Vec<u8> {
    let names = setup::names(world);
    let sections: Vec<String> = render_all(world)
        .into_iter()
        .map(|(title, sheet)| {
            if !detailed_steps {
                return sheet;
            }
            let ctx = if names.is_empty() { None } else { Some(title.as_str()) };
            format!("{sheet}{}", render_steps(world, ctx))
        })
        .collect();
    camcraft_post::text_pdf::build(&sections)
}
