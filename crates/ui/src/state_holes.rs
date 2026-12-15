//! The Model page's grouped "Detect holes" (#6131): one recognition pass per
//! click (`app::operation::detect_hole_groups`), held as view state for the
//! page, with one-click creation of one Drill, Tap, or Thread operation per
//! group through a single undoable `BatchCommand`.
//!
//! Provenance: our own UI glue over `app::operation::hole_groups`; no vendor
//! material.

use camcraft_app::drilling::HoleGroup;
use camcraft_app::operation::{
    create_hole_group_batch, detect_hole_groups, pick_tool_for_hole_group,
    plan_hole_group_operation, GroupOverride, HoleOpKind, PlannedHoleOp, SrcRef,
};
use camcraft_app::setup;

use super::{CommandKind, ErrorScope, State, UiTarget};

/// The last Model-page Detect holes pass: which model, at which document
/// version, and the grouped holes found. View state only; any document change
/// marks it stale.
#[derive(Clone, Debug, Default)]
pub struct HoleScan {
    pub model: String,
    pub doc_version: u64,
    pub found: Vec<HoleGroup>,
}

impl State {
    /// Detect and group axial holes on `model` by diameter and hole type.
    pub(crate) fn detect_model_holes(&mut self, model: &str) {
        let active = setup::active(&self.world);
        let src = SrcRef::Entity(model.to_owned());
        match detect_hole_groups(&self.world, active.as_deref(), &src) {
            Ok(found) => {
                let total: usize = found.iter().map(|g| g.holes.len()).sum();
                *self.status = match found.len() {
                    0 => format!("{model}: no holes found"),
                    n => format!("{model}: {total} hole(s) in {n} group(s)"),
                };
                self.hole_scan = HoleScan {
                    model: model.to_owned(),
                    doc_version: self.doc_version,
                    found,
                };
            }
            Err(e) => {
                self.hole_scan = HoleScan::default();
                self.refuse(ErrorScope::Operation, format!("holes not detected: {e}"));
            }
        }
    }

    /// The held hole-group scan for `model`, when still current.
    #[must_use]
    pub(crate) fn hole_scan_for(&self, model: &str) -> Option<&[HoleGroup]> {
        let s = &self.hole_scan;
        (s.model == model && s.doc_version == self.doc_version).then_some(s.found.as_slice())
    }

    /// Default operation kind (`Drill`, `Tap`, or `Thread`) for a group.
    #[must_use]
    pub(crate) fn hole_group_default_kind(&self, group: &HoleGroup) -> HoleOpKind {
        HoleOpKind::default_for(&self.world, group)
    }

    /// Best fitting tool in the document for a hole group and operation kind.
    #[must_use]
    pub(crate) fn hole_group_tool(&self, group: &HoleGroup, op_kind: HoleOpKind) -> Option<String> {
        pick_tool_for_hole_group(&self.world, group, op_kind)
    }

    /// Create one operation for group `i` of the held scan.
    pub(crate) fn create_from_hole_group(&mut self, model: &str, i: usize, op_kind: HoleOpKind) {
        let Some(g) = self.hole_scan_for(model).and_then(|f| f.get(i)).cloned() else {
            self.refuse(
                ErrorScope::Operation,
                format!("{model}: detect holes again - the list is out of date"),
            );
            return;
        };
        let src = SrcRef::Entity(model.to_owned());
        let ov = GroupOverride { op_kind: Some(op_kind), ..Default::default() };
        let mut reserved = Vec::new();
        match plan_hole_group_operation(&self.world, &src, &g, &ov, &mut reserved) {
            Ok(plan) => self.pending.push_back(CommandKind::CreateHoleOperations {
                doc_version: self.doc_version,
                plans: vec![plan],
            }),
            Err(e) => self.refuse(ErrorScope::Operation, format!("operation not created: {e}")),
        }
    }

    /// Create one Drill, Tap, or Thread operation for every group in the held
    /// scan, in one undoable step.
    pub(crate) fn create_all_hole_groups(&mut self, model: &str) {
        let Some(groups) = self.hole_scan_for(model).map(<[HoleGroup]>::to_vec) else {
            self.refuse(
                ErrorScope::Operation,
                format!("{model}: detect holes again - the list is out of date"),
            );
            return;
        };
        if groups.is_empty() {
            self.refuse(ErrorScope::Operation, format!("{model}: no hole groups to create"));
            return;
        }
        let src = SrcRef::Entity(model.to_owned());
        let mut reserved = Vec::new();
        let mut plans = Vec::with_capacity(groups.len());
        for g in &groups {
            match plan_hole_group_operation(&self.world, &src, g, &GroupOverride::default(), &mut reserved) {
                Ok(plan) => plans.push(plan),
                Err(e) => {
                    self.refuse(ErrorScope::Operation, format!("operations not created: {e}"));
                    return;
                }
            }
        }
        self.pending.push_back(CommandKind::CreateHoleOperations {
            doc_version: self.doc_version,
            plans,
        });
    }

    pub(super) fn run_create_hole_operations(&mut self, doc_version: u64, plans: Vec<PlannedHoleOp>) {
        if self.doc_version != doc_version {
            self.refuse(
                ErrorScope::Operation,
                String::from("operations not created: document changed after hole detection"),
            );
            return;
        }
        let count = plans.len();
        let first = plans.first().map(|p| p.name.clone());
        match create_hole_group_batch(&self.world, &plans) {
            Ok(batch) => {
                self.history.execute(&self.world, batch);
                self.doc_version += 1;
                if let Some(name) = first {
                    self.pending.push_back(CommandKind::Select(Some(name.clone())));
                    self.ui_target = UiTarget::Operation(name);
                }
                *self.status = if count == 1 {
                    String::from("1 hole operation created")
                } else {
                    format!("{count} hole operations created")
                };
            }
            Err(e) => self.refuse(ErrorScope::Operation, format!("operations not created: {e}")),
        }
    }
}
