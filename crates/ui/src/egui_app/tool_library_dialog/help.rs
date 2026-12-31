//! #4456: the short visible help of the tool editor and the regeneration
//! hint. The help lines say what each group changes; the hint says how
//! many operations use the open tool and need regeneration (an unapplied
//! edit makes them need it at Apply; an applied one shows them stale, as
//! the browser and the status bar do). The count reads the operations'
//! own status (`operation::status_of`); it is kept for one document
//! version, so a still frame reads no operation.
//! Provenance: our own wording and a count over our own operation records;
//! no HSMWorks material involved.

use std::cell::RefCell;

use camcraft_app::operation::{self, OpStatus};
use camcraft_app::model;

use crate::state::State;

/// The help line under the CUTTER heading.
pub(crate) const CUTTER_HELP: &str = "Cutter geometry changes the toolpaths of every operation that uses this tool.";
/// The help line under the SHANK heading.
pub(crate) const SHANK_HELP: &str = "The shank sits in the holder; its diameter must fit the holder's clamping range.";
/// The help line under the assembly heading.
pub(crate) const ASSEMBLY_HELP: &str = "The holder and the stick-out set the clearance: the check and the collision tests use them.";
/// The help line on the Recipes tab.
pub(crate) const RECIPES_HELP: &str = "Recipes suggest feeds and speeds. They do not change the cutter's geometry.";

/// The operations that use a tool, and how many of them hold a toolpath
/// (`generated`) and how many of those are stale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Users {
    pub all: usize,
    pub generated: usize,
    pub stale: usize,
}

/// The tool, the document and its version, and the count.
type Kept = (String, (u64, u64), Users);

thread_local! {
    static KEPT: RefCell<Option<Kept>> = const { RefCell::new(None) };
}

/// The operations that use tool `name`, from the cache while the document
/// version stays. The version alone is not the document: two can have the same.
pub(crate) fn users(state: &State, name: &str) -> Users {
    let at = (state.history.identity(), state.doc_version);
    KEPT.with(|k| {
        let mut k = k.borrow_mut();
        if let Some((n, v, u)) = k.as_ref()
            && n == name
            && *v == at
        {
            return *u;
        }
        let mut u = Users::default();
        for (_, e) in model::named_entities(&state.world) {
            if !model::is_operation(&state.world, &e) || model::operation_of(&state.world, &e).is_none_or(|op| op.tool != name) {
                continue;
            }
            u.all += 1;
            match operation::status_of(&state.world, &e) {
                OpStatus::Never => {}
                OpStatus::Ok => u.generated += 1,
                OpStatus::Stale => {
                    u.generated += 1;
                    u.stale += 1;
                }
                // #4480: a failed op with an old path counts as a stale one.
                OpStatus::Failed if model::toolpath_nonempty(&state.world, &e) => {
                    u.generated += 1;
                    u.stale += 1;
                }
                OpStatus::Failed => {}
            }
        }
        *k = Some((name.to_owned(), at, u));
        u
    })
}

/// One help or hint line (nothing for an empty text).
pub(crate) fn show(ui: &mut egui::Ui, text: &str) {
    if !text.is_empty() {
        ui.add(egui::Label::new(egui::RichText::new(text).weak()).wrap());
    }
}

/// "1 operation that uses" or "N operations that use".
fn who(n: usize) -> String {
    if n == 1 { "1 operation that uses".to_owned() } else { format!("{n} operations that use") }
}

/// The hint line of the open tool, or "" when there is nothing to say. An
/// unapplied draft: what Apply does to the operations. Otherwise: the
/// stale operations that use the tool.
pub(crate) fn regeneration_note(state: &State, name: &str, draft_changed: bool) -> String {
    let u = users(state, name);
    if draft_changed {
        return match u.generated {
            0 if u.all == 0 => "Apply changes this tool. No operation uses it.".to_owned(),
            0 => "Apply changes this tool. The operations that use it have no toolpath yet.".to_owned(),
            n => format!("Apply changes this tool. {} it will need regeneration.", who(n)),
        };
    }
    match u.stale {
        0 => String::new(),
        1 => format!("{} this tool needs regeneration: use Regenerate all stale.", who(1)),
        n => format!("{} this tool need regeneration: use Regenerate all stale.", who(n)),
    }
}
