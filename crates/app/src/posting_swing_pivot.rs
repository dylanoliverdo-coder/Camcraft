//! Where the swing clauses measure from (#5455): the point a setup's
//! work-turning rotary pivots about. The index-swing clause
//! (`posting_index_swing.rs`) and its standing sibling
//! (`posting_swing_standing.rs`) read the swept radius of the work, and
//! the tool tip's height, about the rotary's line. A setup whose WCS
//! origin is not on that line (a first side with its work zero on the
//! stock top) states how far the origin is from the pivot, and both
//! clauses measure from `origin - wcs_from_pivot`.
//!
//! Provenance: our own design (issue #5455). The geometry is plain rigid
//! body motion: a turn keeps every point's distance from its own line,
//! and two turns keep the distance from the point where their lines
//! meet - so the radius must be taken from that line or point, never
//! from another one. No vendor implementation inspected.
//!
//! The laws:
//! - **Stated.** `SetupDef::wcs_from_pivot` is the WCS origin less a
//!   point of the rotary line (for two rotaries that turn the work, the
//!   point where their lines meet), mm along the document axes - the
//!   axes the WCS origin itself is stored in. `[0, 0, 0]` states that
//!   the origin is on the pivot.
//! - **Not stated.** A setup whose ops the clauses judge, and that states
//!   no figure, refuses the post by name ([`PIVOT_NOT_STATED`], as #3127
//!   refuses a line off the WCS origin): a reading about the WCS origin
//!   can be too high or too low, and nobody stated which. Decision:
//!   `docs/decisions/5455-refuse-no-pivot.md`.
//! - **Garbled.** A figure that is not finite never reaches a setup (the
//!   command and the loader refuse it, [`invalid`]); one written past
//!   them makes every swept distance non-finite, which the clauses
//!   refuse.

use super::index_swing::{Verdict, verdict};
use crate::{model, setup};
use flecs_ecs::prelude::World;

/// The name of the not-stated refusal, one per setup.
pub const PIVOT_NOT_STATED: &str = "rotary pivot not stated";

/// The setup's stated WCS origin from its rotary pivot (`None`: not
/// stated).
#[must_use]
pub fn stated(world: &World, declared: Option<&str>) -> Option<[f64; 3]> {
    setup::effective(world, declared).and_then(|name| setup::def_of(world, &name)).and_then(|d| d.wcs_from_pivot)
}

/// Whether the swing clauses judge `m`'s work-turning rotary, so that a
/// setup on it must state its figure or be refused at post (#5465: the
/// setup page asks for it on the same test).
#[must_use]
pub fn needed(m: &crate::machine::Machine) -> bool {
    matches!(verdict(m), Some(Verdict::Judged { .. }))
}

/// Why a stated figure is no offset, or `None`.
#[must_use]
pub fn invalid(v: Option<[f64; 3]>) -> Option<String> {
    v.and_then(|v| crate::post::trunnion_mount::invalid("WCS origin from the rotary pivot", v))
}

/// The point the swing clauses measure from, and whether a setup stated
/// it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct About {
    /// The pivot in document coordinates: the WCS origin less the stated
    /// figure, or the WCS origin itself.
    pub point: [f64; 3],
    pub stated: bool,
}

impl About {
    /// What the sweep of two turning rotaries is measured from, for a
    /// message.
    pub(super) fn word(&self) -> &'static str {
        if self.stated { "the stated rotary pivot" } else { "the WCS origin" }
    }

    /// The index-swing refusal's note on a `stacked` sweep (else empty).
    pub(super) fn whence(&self, stacked: bool) -> String {
        if stacked { format!(" (from {}: more than one rotary turns the work)", self.word()) } else { String::new() }
    }
}

/// The pivot of the setup `declared` resolves to.
pub(crate) fn about(world: &World, declared: Option<&str>) -> About {
    let (_, origin) = super::wcs_context(world, declared);
    match stated(world, declared) {
        Some(v) => About { point: [origin[0] - v[0], origin[1] - v[1], origin[2] - v[2]], stated: true },
        None => About { point: origin, stated: false },
    }
}

/// The not-stated refusals: one problem for each setup whose ops the
/// swing clauses judge while it states no `wcs_from_pivot`, in program
/// order, once.
pub(super) fn not_stated(world: &World) -> Vec<String> {
    let Ok(ops) = super::program_ops(world) else {
        return Vec::new(); // the post refuses the program by name first
    };
    let mut names: Vec<Option<String>> = Vec::new();
    for (_, e) in ops {
        let Some(op) = model::operation_of(world, &e) else { continue };
        let Some(m) = crate::machine::of_setup(world, op.setup.as_deref()).1 else { continue };
        if !needed(&m) || stated(world, op.setup.as_deref()).is_some() {
            continue;
        }
        let name = setup::effective(world, op.setup.as_deref());
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
        .into_iter()
        .map(|name| {
            // A document with no setup entity has nowhere to state it yet.
            let (who, fix) = match name {
                Some(n) => (
                    format!("setup {n}"),
                    "state its WCS origin from the rotary pivot on the setup's Machine page (or set_setup_wcs_from_pivot)",
                ),
                None => (
                    "the document's setup".to_owned(),
                    "create a setup and state its WCS origin from the rotary pivot on its Machine page",
                ),
            };
            // #5465: the fix leads, so a toast cut short still says where.
            format!(
                "{PIVOT_NOT_STATED}: {who} - {fix} ([0, 0, 0] when the origin is on the pivot). It turns the \
                 work on a level rotary line but states no wcs_from_pivot: its index swing and tool-change \
                 clearance would be judged as if the WCS origin sat on the rotary's line, so the post is refused"
            )
        })
        .collect()
}
