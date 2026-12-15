//! #4506: which drafts of the tool library editor hold edits that are not
//! applied: the holder, the body and the component stack (the form and the
//! typed name are `library_draft_changed`). Duplicate copies the applied
//! tool, so the footer disables it, and names each draft, while one holds.
//! Provenance: our own view state compared with the document; no HSMWorks
//! material involved.

use camcraft_app::holder_library;
use camcraft_app::model;
use camcraft_app::tool_assembly as ta;
use camcraft_app::tool_body;

use super::State;

const EPS: f64 = 1e-9;

impl State {
    /// The editor of the library window and the name of the tool in it, when
    /// the document has that tool. The editor's own holder and body drafts
    /// are read here, not `tool_profile_ui` and `tool_body_ui` (the shape
    /// window's).
    fn library_editor(&self) -> Option<(&super::tool_library_dialog::ToolEditorView, String)> {
        let e = self.tool_library.as_ref()?.editor.as_ref()?;
        let name = e.draft.name.clone();
        model::find_by_name(&self.world, &name).map(|_| (e, name))
    }

    /// The holder draft (a library pick, its gauge and projection, or the
    /// custom outline) differs from the holder the tool has.
    #[must_use]
    pub(crate) fn holder_draft_changed(&self) -> bool {
        let Some((e, name)) = self.library_editor() else {
            return false;
        };
        let d = &e.holder;
        if d.tool != name {
            return false;
        }
        let entity = model::find_by_name(&self.world, &name);
        let landed = entity.as_ref().and_then(|x| tool_body::body_of(&self.world, x));
        let spun = landed.as_ref().and_then(|b| b.spun.as_ref());
        if d.custom != spun.is_some() || (d.custom && spun.is_some_and(|s| s.points() != d.points.as_slice())) {
            return true;
        }
        let stored = landed.as_ref().and_then(|b| b.library.as_ref());
        let Some(pick) = d.library.as_deref() else {
            return false;
        };
        let Some(r) = stored else {
            return true;
        };
        let shank = entity.as_ref().and_then(|x| model::tool_of(&self.world, x)).map_or(0.0, |t| t.shank_d);
        let same_entry = pick == r.entry || holder_library::resolve(pick, shank).is_ok_and(|e| e.name() == r.entry);
        !same_entry || (d.gauge - r.gauge_len).abs() > EPS || (d.projection - r.projection).abs() > EPS
    }

    /// The body draft (an imported mesh, or a placement edit of the landed
    /// body) differs from the body the tool has.
    #[must_use]
    pub(crate) fn body_draft_changed(&self) -> bool {
        let Some((e, name)) = self.library_editor() else {
            return false;
        };
        let d = &e.body;
        if d.tool != name {
            return false;
        }
        let landed = model::find_by_name(&self.world, &name).and_then(|x| tool_body::body_of(&self.world, &x));
        match landed.as_ref() {
            None => !d.facets.is_empty(),
            Some(b) => {
                !std::sync::Arc::ptr_eq(&b.facets, &d.facets)
                    || d.axis != [0.0, 0.0, 1.0]
                    || d.offset.abs() > EPS
                    || d.pieces != camcraft_app::tool_body_assembly::pieces_of(b)
            }
        }
    }

    /// The component stack draft differs from the stack the tool has. A
    /// draft read at an older `doc_version` is read again, so it is not one.
    #[must_use]
    pub(crate) fn stack_draft_changed(&self) -> bool {
        let Some((_, name)) = self.library_editor() else {
            return false;
        };
        let Some(d) = self.tool_library.as_ref().and_then(|v| v.stack.as_ref()) else {
            return false;
        };
        if d.tool != name || d.synced != self.doc_version {
            return false;
        }
        let stored = model::find_by_name(&self.world, &name)
            .and_then(|e| ta::assembly_of(&self.world, &e))
            .map(|a| a.0)
            .unwrap_or_default();
        d.links != stored
    }

    /// Each draft of the open editor with unapplied edits, by the name of
    /// its Apply button, in the order of the tabs. The footer reads the
    /// holder, body and stack drafts as of the previous frame (the page
    /// draw mirrors them after the footer); the lag is one frame at most.
    #[must_use]
    pub(crate) fn unapplied_drafts(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.library_draft_changed() {
            out.push("the tool form");
        }
        if self.holder_draft_changed() {
            out.push("the holder (Apply holder or Apply profile)");
        }
        if self.body_draft_changed() {
            out.push("the body (Apply body)");
        }
        if self.stack_draft_changed() {
            out.push("the component stack (Apply stack)");
        }
        out
    }
}

