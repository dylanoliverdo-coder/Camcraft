//! A tool of My tools on its way into a document (#7637): what "Add to
//! document" gives the import. Its stack is fitted to the component table of
//! the document, its speed is held to the spindle of the machine, and a tool
//! without a holder takes the default one of the machine, as a shipped tool
//! does (`AddTool`). Each change has a line for the user.
//! Provenance: our own rules, the ones of `AddTool` (#828, #6537).

use flecs_ecs::prelude::World;

use super::parts;
use crate::commands::tool_body::default_holder_body;
use crate::commands::tool::clamp::hold_saved;
use crate::tool_library::LibraryTool;

/// `tool` with its stack over the rows of the document, and the lines about
/// the ids that its parts had to give up.
fn fitted(world: &World, mut tool: LibraryTool) -> Result<(LibraryTool, Vec<String>), String> {
    let mut notes = Vec::new();
    if let Some(a) = &tool.assembly {
        let (a, renamed) = parts::fit(a, &mut crate::tool_assembly::components(world))?;
        notes.extend(renamed.into_iter().map(|(was, is)| format!("the document has another tool component '{was}': the one of this tool is '{is}'")));
        tool.assembly = Some(a);
    }
    Ok((tool, notes))
}

/// `tool` as it lands in the document, with a line for each thing that is not
/// as it was saved. A stored holder stands; so does a speed that the spindle
/// of the machine reaches.
pub fn for_document(world: &World, tool: LibraryTool) -> Result<(LibraryTool, Vec<String>), String> {
    let (mut tool, mut notes) = fitted(world, tool)?;
    if tool.body.is_none()
        && tool.assembly.is_none()
        && let Some(entry) = crate::machine::of(world).1.and_then(|m| m.default_holder)
    {
        match default_holder_body(&tool.tool, &tool.name, &entry) {
            Ok(body) => {
                tool.body = Some(body);
                notes.push(format!("holder {entry} (machine default - judged no smaller than the tool's holder cylinder)"));
            }
            Err(e) => notes.push(format!("the machine's default holder {entry} was not applied - {e}")),
        }
    }
    if let Some((held, said)) = hold_saved(world, &tool.name, &tool.tool) {
        tool.tool = held;
        notes.push(said);
    }
    let rpm = crate::posting::posted_rpm(&tool.tool);
    notes.extend(crate::machine::of(world).1.and_then(|m| crate::machine::spindle_range_warning(&m, &tool.name, rpm)));
    Ok((tool, notes))
}

/// Whether the document holds this very tool under its name: as it was saved,
/// or as "Add to document" would land it now.
#[must_use]
pub fn is_in(world: &World, tool: &LibraryTool) -> bool {
    let Ok(held) = super::of_document(world, &tool.name) else { return false };
    let same = |t: &LibraryTool| parts::same(t, &held).unwrap_or(false);
    same(tool) || for_document(world, tool.clone()).is_ok_and(|(t, _)| same(&t))
}
