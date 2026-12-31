//! Paste of a copied operation under a free name: the name skips each
//! document name, model group labels included (#4596), and each name that a
//! row of the operation list shows (#8984).
//! Provenance: our own Browser copy/paste law; no vendor material consulted.

use camcraft_app::row_names;

use super::{CommandKind, State};

impl State {
    /// Paste into the setup that the copy came from.
    pub(crate) fn paste_operation(&mut self) {
        self.paste_clip(None);
    }

    /// Paste at the end of the setup `setup` (`None`: the unnamed one), from its own menu.
    pub(crate) fn paste_operation_into(&mut self, setup: Option<&str>) {
        self.paste_clip(Some(setup));
    }

    fn paste_clip(&mut self, into: Option<Option<&str>>) {
        let Some(mut clip) = self.operation_clipboard.clone() else {
            *self.status = String::from("nothing to paste: copy an operation first");
            return;
        };
        if let Some(setup) = into {
            clip.operation.setup = setup.map(str::to_owned);
        }
        let base = format!("{} Copy", clip.label);
        let mut suffix = 1usize;
        let name = loop {
            let candidate = if suffix == 1 { base.clone() } else { format!("{base} {suffix}") };
            if row_names::is_free(&self.world, &candidate) {
                break candidate;
            }
            let Some(next) = suffix.checked_add(1) else {
                *self.status = String::from("paste failed: too many copies of this operation");
                return;
            };
            suffix = next;
        };
        // #8412: the part can have turned since the copy, and it can lie another
        // way in the setup that the copy goes to.
        if let Err(why) = clip.places.place(&self.world, &name, &mut clip.operation, &mut clip.needs_review) {
            *self.status = format!("paste failed: {why}");
            return;
        }
        self.queue(CommandKind::PasteOperation { name, operation: clip.operation, needs_review: clip.needs_review, open: clip.open });
    }
}
