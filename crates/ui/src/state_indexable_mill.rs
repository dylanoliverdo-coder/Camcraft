//! #6120: state and command execution for the Tool Library's
//! "New indexable mill…" creation flow. Builds on the built-in component
//! library and [`camcraft_app::commands::CreateIndexableMill`] so creating
//! an indexable mill from a body, an insert (with optional per-seat
//! overrides), and a seat count is one undoable step.

use camcraft_app::commands::CreateIndexableMill;
use camcraft_app::component_fit::check_insert_fit;
use camcraft_app::component_library::LibraryComponent;
use camcraft_app::milling_cutter::{MillingCutter, MillingError, SeatAssignment, derive_seats, effective_seats};
use camcraft_app::model;

use crate::state::{ErrorScope, State, ToolSource};

/// Draft state for the "New indexable mill…" modal dialog.
#[derive(Clone, Debug, PartialEq)]
pub struct IndexableMillDraft {
    pub name: String,
    pub body_id: String,
    pub group_insert_id: Option<String>,
    pub seat_count: u32,
    pub show_overrides: bool,
    /// Per-seat override entries: `(seat_label, override_insert_id)`.
    /// Presence in this list overrides the group insert for that seat;
    /// `None` explicitly leaves that seat incomplete/unassigned.
    pub overrides: Vec<(String, Option<String>)>,
    pub error: Option<String>,
}

impl IndexableMillDraft {
    /// Seat labels for the selected body and seat count (`CSW1_1..CSW1_N`
    /// for a single-port body with `seat_count > 1`, else the body's ports).
    #[must_use]
    pub fn seat_labels(body: &LibraryComponent, seat_count: u32) -> Vec<String> {
        let ports = body.component.ports();
        if ports.len() == 1 && seat_count > 1 {
            let base = ports[0];
            (1..=seat_count).map(|i| format!("{base}_{i}")).collect()
        } else {
            ports.into_iter().map(str::to_owned).collect()
        }
    }

    /// Preview derivation of this draft against `lib` (for live UI feedback).
    pub fn preview(
        &self,
        lib: &[LibraryComponent],
    ) -> Result<(MillingCutter, Option<String>), String> {
        let Some(body) = lib.iter().find(|c| c.component.id() == self.body_id) else {
            return Err("pick a cutter body".into());
        };
        let Some(mut spec) = body.milling else {
            return Err(format!(
                "'{}' has no indexable cutter body facts",
                body.component.name()
            ));
        };
        spec.seat_count = Some(self.seat_count);
        let group = self
            .group_insert_id
            .as_deref()
            .and_then(|id| lib.iter().find(|c| c.component.id() == id));
        let mut seat_assign = SeatAssignment {
            group_insert: group.map(|i| &i.component),
            overrides: Vec::new(),
        };
        for (port, ov_id) in &self.overrides {
            let ov = ov_id
                .as_deref()
                .and_then(|id| lib.iter().find(|c| c.component.id() == id));
            seat_assign
                .overrides
                .push((port.clone(), ov.map(|i| &i.component)));
        }
        let seats = effective_seats(&body.component, &spec, &seat_assign)
            .map_err(|e: MillingError| e.to_string())?;
        let cutter = derive_seats(&body.component, &spec, &seat_assign)
            .map_err(|e: MillingError| e.to_string())?;
        let primary = seats
            .first()
            .and_then(|(_, comp)| lib.iter().find(|c| c.component.id() == comp.id()));
        let grade = primary
            .and_then(|i| i.running.as_ref())
            .and_then(|r| r.insert_grade.clone());
        Ok((cutter, grade))
    }
}

/// Suggest a default tool name from `body` and `insert` that is not yet in `world`.
#[must_use]
pub fn suggested_name(
    world: &flecs_ecs::prelude::World,
    body: &LibraryComponent,
    insert: Option<&LibraryComponent>,
) -> String {
    let base = match insert.and_then(|i| i.component.insert()) {
        Some(spec) => {
            let dc = body.milling.map_or(0.0, |m| m.dc);
            format!("IM-{dc:.0}-{spec}")
        }
        None => format!("IM-{}", body.component.name()),
    };
    if model::find_by_name(world, &base).is_none() {
        return base;
    }
    let mut n = 2u32;
    loop {
        let candidate = format!("{base} ({n})");
        if model::find_by_name(world, &candidate).is_none() {
            return candidate;
        }
        n += 1;
    }
}

/// First compatible insert in `lib` for `body`, if any.
#[must_use]
pub fn first_compatible_insert<'a>(
    body: &LibraryComponent,
    lib: &'a [LibraryComponent],
) -> Option<&'a LibraryComponent> {
    let first_port = body.component.ports().first().copied()?;
    lib.iter()
        .filter(|c| c.component.insert().is_some())
        .find(|ins| check_insert_fit(&body.component, first_port, &ins.component).is_ok())
}

impl State {
    /// Open the "New indexable mill…" modal seeded with the first starter body
    /// and its first compatible insert.
    pub fn open_indexable_mill(&mut self) {
        let lib = self.component_library();
        let bodies: Vec<&LibraryComponent> =
            lib.all.iter().filter(|c| c.milling.is_some()).collect();
        let Some(first_body) = bodies.first().copied() else {
            let reason = lib
                .error
                .clone()
                .unwrap_or_else(|| "no indexable cutter bodies are available in the library".to_owned());
            self.refuse(ErrorScope::Tool, reason);
            return;
        };
        let first_ins = first_compatible_insert(first_body, &lib.all);
        let seat_count = first_body
            .milling
            .and_then(|m| m.seat_count)
            .unwrap_or_else(|| {
                u32::try_from(first_body.component.ports().len().max(1)).unwrap_or(1)
            });
        let name = suggested_name(&self.world, first_body, first_ins);
        let draft = IndexableMillDraft {
            name,
            body_id: first_body.component.id().to_owned(),
            group_insert_id: first_ins.map(|i| i.component.id().to_owned()),
            seat_count,
            show_overrides: false,
            overrides: Vec::new(),
            error: None,
        };
        if let Some(view) = self.tool_library.as_mut() {
            view.indexable_mill = Some(draft);
        }
    }

    /// Execute the current "New indexable mill…" draft in one undo step.
    pub fn commit_indexable_mill(&mut self) -> Result<String, String> {
        let Some(draft) = self
            .tool_library
            .as_ref()
            .and_then(|v| v.indexable_mill.clone())
        else {
            return Err("no indexable mill draft is open".into());
        };
        let lib = self.component_library();
        let Some(body) = lib.all.iter().find(|c| c.component.id() == draft.body_id) else {
            return Err("pick a cutter body".into());
        };
        let group_insert = draft
            .group_insert_id
            .as_deref()
            .and_then(|id| lib.all.iter().find(|c| c.component.id() == id));
        let overrides: Vec<(String, Option<&LibraryComponent>)> = draft
            .overrides
            .iter()
            .map(|(port, ov_id)| {
                let ov = ov_id
                    .as_deref()
                    .and_then(|id| lib.all.iter().find(|c| c.component.id() == id));
                (port.clone(), ov)
            })
            .collect();
        let cmd = CreateIndexableMill::new(
            &self.world,
            &draft.name,
            body,
            group_insert,
            draft.seat_count,
            &overrides,
        )
        .map_err(|e| e.to_string())?;
        self.history.execute(&self.world, cmd);
        self.doc_version += 1;
        let created = draft.name.trim().to_owned();
        if let Some(view) = self.tool_library.as_mut() {
            view.indexable_mill = None;
            view.source = ToolSource::Document;
        }
        let msg = format!("created indexable mill '{created}'");
        *self.status = msg.clone();
        Ok(msg)
    }
}
