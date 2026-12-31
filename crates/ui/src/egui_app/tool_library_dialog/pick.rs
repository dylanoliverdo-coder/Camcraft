//! Choose a project tool or a separate library copy when a name is shared.
//! Provenance: our own tool records and flow v2 sections 2.2 and 2.5.

use camcraft_app::schema::{ToolAssembly, ToolBody};
use camcraft_app::spun::SpunProfile;
use camcraft_app::tool_library::LibraryTool;
use camcraft_app::tools::Tool;
use camcraft_app::units::Unit;
use camcraft_app::{model, tool_assembly, tool_body, tool_cutter};
use egui::Id;
use solidcraft_ui_kit::{Action, Tone};

use super::library_diff::{self, Change};
use crate::egui_app::kit_prompt::{self, Labels, Prompt};
use crate::state::{CommandKind, ErrorScope, State, ToolRow, ToolSource, ToolUse};

/// A frozen comparison. The document revision is checked again on dispatch.
#[derive(Clone, Debug)]
pub(crate) struct Choice {
    at: u64,
    to: Option<ToolUse>,
    project: Option<String>,
    copy: LibraryTool,
    mine: bool,
    rows: Vec<Change>,
    note: String,
}

pub(in crate::egui_app) fn choose(state: &mut State, row: ToolRow) {
    let Some(v) = state.tool_library.as_ref() else { return };
    let to = v.target.clone();
    if v.source == ToolSource::Catalog && row.name_taken() {
        match compare(state, row, to) {
            Ok(choice) => {
                if let Some(v) = state.tool_library.as_mut() {
                    v.choice = Some(Box::new(choice));
                }
            }
            Err(why) => state.refuse(ErrorScope::Tool, why),
        }
        return;
    }
    let name = row.name;
    let add = (!row.in_document).then(|| if row.mine {
        CommandKind::AddMyTool(name.clone())
    } else {
        CommandKind::AddCatalogTool { name: name.clone(), tool: row.tool }
    });
    dispatch(state, to, name, add);
}

fn dispatch(state: &mut State, to: Option<ToolUse>, tool: String, add: Option<CommandKind>) {
    match to {
        Some(to) => state.pending.push_back(CommandKind::UseTool { at: state.doc_version, to, tool, add: add.map(Box::new) }),
        None => state.pending.extend(add),
    }
}

fn compare(state: &mut State, row: ToolRow, to: Option<ToolUse>) -> Result<Choice, String> {
    let name = row.name;
    let mut copy = if row.mine {
        state.tool_list.mine.tools().iter().find(|t| t.name == name).cloned().ok_or("Read My tools again.")?
    } else {
        LibraryTool::bare(&name, row.tool)
    };
    let w = &state.world;
    let e = model::find_by_name(w, &name).ok_or("The document changed. Choose the tool again.")?;
    copy.name = (2..=9999).map(|k| format!("{name} ({k})")).find(|n| model::name_is_free(w, n)).ok_or("No free name for a copy.")?;
    let mut note = format!("Add the library tool as {}. The original stays as it is.", copy.name);
    let Some(here) = model::tool_of(w, &e) else {
        note = format!("Another item is called {name}. {note}");
        return Ok(Choice { at: state.doc_version, to, project: None, copy, mine: row.mine, rows: Vec::new(), note });
    };
    let u = state.units();
    // What the user compares is the tool as it would land, from the code that
    // lands it. One that cannot land is still shown, with the reason.
    let lands = match state.as_it_lands(copy.clone(), row.mine) {
        Ok((lands, said)) => {
            for line in said {
                note.push_str(&format!(" {}.", line.trim_end_matches('.')));
            }
            lands
        }
        Err(why) => {
            note = format!("The library tool cannot be added: {why}. The original stays as it is.");
            copy.clone()
        }
    };
    let mut rows = library_diff::changes(&here, &lands.tool, u);
    let body = tool_body::body_of(w, &e);
    let holder = |body: Option<&ToolBody>, tool: &Tool| {
        let mut words = library_diff::holder_words(body, tool, u);
        let Some(b) = body else { return words };
        if b.library.is_none() && b.spun.is_some() {
            words.push_str(&format!(" · {}", profile(b.spun.as_ref(), u)));
        } else if b.library.is_some() && b.machine_default {
            words.push_str(" (machine default)");
        }
        words
    };
    let (left, mut right) = (holder(body.as_ref(), &here), holder(lands.body.as_ref(), &lands.tool));
    if left == right && body != lands.body {
        right.push_str(" (different shape or setting)");
    }
    rows.push(Change { what: "Holder".into(), here: left, library: right });
    let cutter = tool_cutter::cutter_of(w, &e);
    if cutter != lands.cutter {
        rows.push(Change { what: "Cutter profile".into(), here: profile(cutter.as_ref(), u), library: profile(lands.cutter.as_ref(), u) });
    }
    let stack = tool_assembly::assembly_of(w, &e);
    if stack.is_some() || lands.assembly.is_some() {
        let parts = |s: Option<&ToolAssembly>| s.map_or_else(|| "No stack".into(), |a| a.0.iter().map(|l| l.component.as_str()).collect::<Vec<_>>().join(", "));
        rows.push(Change { what: "Components".into(), here: parts(stack.as_ref()), library: parts(lands.assembly.as_ref().map(|a| &a.stack)) });
    }
    let fits = state.tool_use().is_some_and(|(info, _)| info.accepts(here.kind));
    if to.is_some() && !fits {
        note.push_str(" The project tool is the wrong type for this operation.");
    }
    Ok(Choice { at: state.doc_version, to, project: fits.then_some(name), copy, mine: row.mine, rows, note })
}

fn profile(p: Option<&SpunProfile>, u: Unit) -> String {
    let n = |v| library_diff::number(v, u);
    p.map_or_else(|| "From dimensions".to_owned(), |p| {
        p.points().iter().map(|v| format!("Z{} R{} arc {} {}", n(v.z), n(v.r), n(v.arc), u.suffix())).collect::<Vec<_>>().join(" · ")
    })
}

pub(super) fn confirm(ctx: &egui::Context, state: &mut State) {
    let Some(v) = state.tool_library.as_mut() else { return };
    let Some(c) = v.choice.take() else { return };
    if c.at != state.doc_version || v.target != c.to {
        state.refuse(ErrorScope::Tool, "The document changed. Choose the tool again.".to_owned());
        return;
    }
    let labels = Labels { ok: "Add library tool", left: c.project.as_ref().map(|_| "Use project tool"), cancel: "Cancel" };
    let keys = kit_prompt::takes_keys(state, Prompt::CutRecipe);
    let answer = kit_prompt::ask(ctx, Id::unique("choose-cutter"), ("settings", "Same name, different tools", Tone::Info), &labels, keys, |ui| {
        library_diff::table(ui, &c.rows, if c.mine { "My tools" } else { "Shipped" });
        kit_prompt::message(ui, &c.note);
    });
    match answer {
        None => {
            if let Some(v) = state.tool_library.as_mut() {
                v.choice = Some(c);
            }
        }
        Some(Action::Ok) => {
            let name = c.copy.name.clone();
            let add = if c.mine {
                CommandKind::AddLibraryCopy(Box::new(c.copy))
            } else {
                CommandKind::AddCatalogTool { name: name.clone(), tool: c.copy.tool }
            };
            dispatch(state, c.to, name, Some(add));
        }
        Some(Action::Apply) => {
            if let Some(name) = c.project {
                dispatch(state, c.to, name, None);
            }
        }
        _ => {}
    }
}
