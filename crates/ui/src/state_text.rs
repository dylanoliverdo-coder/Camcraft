//! Typed text from the UI (#2679, #7195): the text form's draft, its pick
//! on the stock top, and the commands it queues. The Stock page places a
//! text profile with one `InsertText`. The Engrave page (#7195) places
//! one and makes it the operation's Source in one undo step
//! (`InsertText` and `EditOperationLinks`), and updates the profile it
//! engraves in one undo step: a placement edit is one `MoveSketch`, a new
//! string, height or spacing is `DeleteEntity` and `InsertText` under the
//! same name. The profile stays a shared stock profile (decision
//! `docs/decisions/7195-engrave-text-on-page.md`).
//!
//! Provenance: our own UI state over this repo's commands; no vendor
//! material consulted.

use std::sync::Arc;

use camcraft_app::commands::{BatchCommand, Command, CommandError, DeleteEntity, EditOperationLinks, InsertText, TextOptions};
use camcraft_app::geometry::{Point3, transform_inverse_point};
use camcraft_app::operation::SrcRef;
use camcraft_app::sketch_data::SketchData;
use camcraft_app::{model, setup, sketch};

use super::{ErrorScope, State, UiTarget};

/// Unsaved text and placement for the page that opened the form.
#[derive(Clone, Debug)]
pub(crate) struct TextDraft {
    pub setup: Option<String>,
    pub options: TextOptions,
    pub picking: bool,
    /// #7195: the Engrave operation whose page opened the form; `None`:
    /// the Stock group of the setup page.
    pub op: Option<String>,
    /// #7195: the typed-text profile the form edits, as it was seeded.
    pub edits: Option<(String, TypedText)>,
}

/// #7195: the options a typed-text profile was made from, and the strokes
/// it got. Only a profile that holds these very strokes is that text.
#[derive(Clone, Debug)]
pub(crate) struct TypedText {
    pub data: Arc<SketchData>,
    pub options: TextOptions,
}

impl State {
    pub(crate) fn start_text_profile(&mut self) {
        self.sketch_ui.text = Some(TextDraft {
            setup: setup::active(&self.world),
            options: TextOptions {
                text: String::new(),
                height: 5.0,
                letter_spacing: 0.0,
                x: 0.0,
                y: 0.0,
                angle_deg: 0.0,
                name: None,
            },
            picking: false,
            op: None,
            edits: None,
        });
    }

    pub(crate) fn sweep_text_profile(&mut self) {
        if let Some(draft) = &self.sketch_ui.text
            && !(self.properties_shown
                && match &draft.op {
                    None => crate::setup_groups::page_setup(self).is_some_and(|page| page == draft.setup && page == setup::active(&self.world)),
                    Some(op) => self.pane_target() == UiTarget::Operation(op.clone()),
                })
        {
            self.sketch_ui.text = None;
        }
    }

    pub(crate) fn text_pick_collecting(&self) -> bool {
        self.sketch_ui.text.as_ref().is_some_and(|draft| draft.picking)
    }

    pub(crate) fn take_text_pick(&mut self, [x, y, z]: [f64; 3]) {
        let Some(draft) = self.sketch_ui.text.as_mut() else {
            return;
        };
        let local = sketch::face_frame(&self.world, draft.setup.as_deref())
            .map(|face| transform_inverse_point(Point3::new(x, y, z), face.pos, face.rot));
        let Some(local) = local.filter(|p| p.is_finite() && p.z.abs() < 1e-5) else {
            *self.status = "Click the top face of the stock".into();
            return;
        };
        draft.options.x = local.x;
        draft.options.y = local.y;
        draft.picking = false;
        *self.status = "Text position set on the stock top".into();
    }

    pub(crate) fn insert_text_profile(&mut self, setup: Option<&str>, options: &TextOptions) {
        if setup::active(&self.world).as_deref() != setup {
            self.refuse(ErrorScope::Setup, "Text profile not placed: the active setup changed".into());
            return;
        }
        let name = match InsertText::new(&self.world, setup, options) {
            Ok(cmd) => cmd.name().to_owned(),
            Err(err) => return self.refuse(ErrorScope::Setup, format!("Text profile not placed: {err}")),
        };
        let insert = Step::Insert(setup.map(str::to_owned), TextOptions { name: Some(name.clone()), ..options.clone() });
        if let Err(err) = self.run_steps(&format!("Insert text {name}"), vec![insert]) {
            return self.refuse(ErrorScope::Setup, format!("Text profile not placed: {err}"));
        }
        *self.status = format!("Placed {name} on the stock top. Select it as the source of an Engrave operation.");
        self.sketch_ui.text = None;
        self.remember_typed(&name, options);
    }

    /// #7195: open the Engrave page's text form for operation `op`, empty
    /// on the setup the operation cuts in.
    pub(crate) fn start_engrave_text(&mut self, op: &str, setup: Option<String>) {
        self.start_text_profile();
        if let Some(draft) = self.sketch_ui.text.as_mut() {
            draft.setup = setup;
            draft.op = Some(op.to_owned());
        }
    }

    /// #7195: open the form on the typed-text profile `name`, with the
    /// values it was made from and where it lies now.
    pub(crate) fn edit_engrave_text(&mut self, op: &str, name: &str) {
        let Some(typed) = self.typed_text_of(name) else { return };
        let setup = sketch::find(&self.world, name).and_then(|(_, s)| s.setup);
        self.start_engrave_text(op, setup);
        if let Some(draft) = self.sketch_ui.text.as_mut() {
            draft.options = typed.options.clone();
            draft.edits = Some((name.to_owned(), typed));
        }
    }

    /// The text a profile was made from in this session, with its live
    /// placement; `None` when `name` holds no such strokes.
    pub(crate) fn typed_text_of(&self, name: &str) -> Option<TypedText> {
        let (entity, profile) = sketch::find(&self.world, name)?;
        let typed = self.sketch_ui.typed.iter().rev().find(|t| Arc::ptr_eq(&t.data, &profile.data))?;
        let (x, y, angle_deg) = model::transform_of(&self.world, &entity).and_then(sketch::face_placement)?;
        let options = TextOptions { x, y, angle_deg, name: None, ..typed.options.clone() };
        Some(TypedText { data: profile.data, options })
    }

    /// Keep the options that made the profile `name` (just placed).
    fn remember_typed(&mut self, name: &str, options: &TextOptions) {
        if let Some((_, profile)) = sketch::find(&self.world, name) {
            let options = TextOptions { name: None, ..options.clone() };
            self.sketch_ui.typed.push(TypedText { data: profile.data, options });
        }
    }

    /// #7195 "Engrave this text": place the text on the stock of `setup`
    /// and make it the Source of operation `op`, in one undo step. A
    /// refusal changes nothing and keeps the form.
    pub(crate) fn engrave_text(&mut self, op: &str, setup: Option<&str>, options: &TextOptions) {
        let name = match InsertText::new(&self.world, setup, options) {
            Ok(cmd) => cmd.name().to_owned(),
            Err(err) => return self.refuse(ErrorScope::Operation, format!("Text profile not placed: {err}")),
        };
        let mut steps = vec![Step::Insert(setup.map(str::to_owned), TextOptions { name: Some(name.clone()), ..options.clone() })];
        // A page with no operation behind it takes the Source on its draft.
        if model::find_by_name(&self.world, op).is_some_and(|e| model::is_operation(&self.world, &e)) {
            steps.push(Step::Link(op.to_owned(), name.clone()));
        }
        if let Err(err) = self.run_steps(&format!("Engrave text {name}"), steps) {
            return self.refuse(ErrorScope::Operation, format!("Text profile not placed: {err}"));
        }
        self.op_ui.src_kind = 1;
        self.op_ui.src_name.clone_from(&name);
        self.remember_typed(&name, options);
        *self.status = format!("Placed {name} on the stock top as the Source of {op}.");
    }

    /// #7195 "Update text": change the typed-text profile `name` to
    /// `options` in one undo step, under the same name, so each operation
    /// that engraves it follows (and reads Stale). A refusal changes nothing.
    pub(crate) fn update_engrave_text(&mut self, name: &str, options: &TextOptions) {
        let Some(old) = self.typed_text_of(name) else {
            return self.refuse(ErrorScope::Operation, format!("Text profile not updated: '{name}' is not a typed text of this session"));
        };
        let (o, n) = (&old.options, options);
        if o.text == n.text && o.height == n.height && o.letter_spacing == n.letter_spacing {
            return self.move_sketch(name, n.x, n.y, n.angle_deg);
        }
        let setup = sketch::find(&self.world, name).and_then(|(_, s)| s.setup);
        // Check the new text first, under a free name: a refusal names the
        // text's own fault, not the name the profile still holds.
        let fresh = TextOptions { name: None, ..options.clone() };
        if let Err(err) = InsertText::new(&self.world, setup.as_deref(), &fresh) {
            return self.refuse(ErrorScope::Operation, format!("Text profile not updated: {err}"));
        }
        let same = TextOptions { name: Some(name.to_owned()), ..options.clone() };
        let steps = vec![Step::Delete(name.to_owned()), Step::Insert(setup, same)];
        if let Err(err) = self.run_steps(&format!("Update text {name}"), steps) {
            return self.refuse(ErrorScope::Operation, format!("Text profile not updated: {err}"));
        }
        self.remember_typed(name, options);
        *self.status = format!("Updated {name} to \"{}\".", options.text);
    }

    /// Run `steps` in order as one undo step. Each is built on the document
    /// the step before left; a refusal takes the earlier steps back and
    /// leaves the document as it was.
    fn run_steps(&mut self, label: &str, steps: Vec<Step>) -> Result<(), CommandError> {
        self.history.begin_group(label);
        for step in steps {
            let built: Result<Box<dyn Command>, CommandError> = match step {
                Step::Delete(n) => DeleteEntity::new(&self.world, &n).map(|c| Box::new(c) as Box<dyn Command>),
                Step::Insert(setup, o) => InsertText::new(&self.world, setup.as_deref(), &o).map(|c| Box::new(c) as Box<dyn Command>),
                Step::Link(op, n) => EditOperationLinks::new(&self.world, &op, None, Some(SrcRef::Entity(n))).map(|c| Box::new(c) as Box<dyn Command>),
            };
            match built {
                Ok(cmd) => self.history.execute(&self.world, BatchCommand::new(label, vec![cmd])),
                Err(err) => {
                    self.history.rollback_group(&self.world);
                    return Err(err);
                }
            }
        }
        self.history.commit_group();
        self.doc_version += 1;
        Ok(())
    }
}

/// One command of a text edit, built when its turn comes.
enum Step {
    /// Remove the profile of this name.
    Delete(String),
    /// Place a text on the stock of a setup.
    Insert(Option<String>, TextOptions),
    /// Make the profile (second) the Source of the operation (first).
    Link(String, String),
}
