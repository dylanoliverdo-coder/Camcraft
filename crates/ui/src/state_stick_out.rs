//! The stick-out of the tool editor's holder draft: from the tip to the face
//! of the holder. The number in the field is worked out again on each read,
//! from three facts: what the user typed in this edit, what the document has,
//! and the length of the tool in the form (flutes and shank together).
//! - It follows the length, longer and shorter, while the stored stick-out is
//!   equal to the stored length.
//! - A stick-out that was measured (typed now, or stored with another number
//!   than the length) stays, whatever happens to the length.
//! - It is never longer than the tool outside the holder: the collision check
//!   would sweep a shank that is not there, and the holder too high. A shorter
//!   length takes it down; a longer one that the user types is refused.
//! - A look changes nothing, also when the document breaks the last rule.
//!
//! Provenance: our own rule over our own tool record; no HSMWorks material
//! involved.

use camcraft_app::holder_library::HolderRef;
use camcraft_app::model;
use camcraft_app::tool_body;
use camcraft_app::units::{self, Unit};

use crate::state::tool_rename::Entity;
use crate::state::{CommandKind, State, ToolProfileUi, ToolUi};

/// Two lengths closer than this are one (mm).
pub(crate) const SAME: f64 = 1e-6;

/// What the holder draft knows of its stick-out besides the number shown.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StickOut {
    /// The number that the user typed in this edit, and the length of the
    /// tool in the form at that moment.
    typed: Option<(f64, f64)>,
    /// The number that the draft gave the field: another one is typed.
    shown: Option<f64>,
}

/// The stick-out and the length of the tool that the document has.
#[derive(Clone, Copy, Debug)]
struct Stored {
    stick_out: f64,
    length: f64,
    /// The draft still has the holder of the document.
    same_holder: bool,
}

/// What the page says about the stick-out before anything lands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum StickOutWord {
    /// It follows the new length.
    Follows(f64),
    /// The tool got shorter than the measured stick-out.
    Lowered { from: f64, to: f64 },
    /// It is longer than the tool outside the holder; `typed` in this edit,
    /// or as the document has it.
    TooLong { stick_out: f64, length: f64, typed: bool },
}

impl StickOutWord {
    /// How the page marks it: Apply refuses only a number that the user typed.
    #[must_use]
    pub(crate) fn status(self) -> solidcraft_ui_kit::CheckStatus {
        use solidcraft_ui_kit::CheckStatus;
        match self {
            Self::Follows(_) => CheckStatus::Ok,
            Self::Lowered { .. } | Self::TooLong { typed: false, .. } => CheckStatus::Warning,
            Self::TooLong { typed: true, .. } => CheckStatus::Error,
        }
    }

    #[must_use]
    pub(crate) fn text(self, u: Unit) -> String {
        let l = |v: f64| format!("{} {}", units::len(v, u, 3), u.suffix());
        match self {
            Self::Follows(to) => format!("The stick-out follows the length: {}.", l(to)),
            Self::Lowered { from, to } => format!("The tool is shorter now: the stick-out goes down from {} to {}.", l(from), l(to)),
            Self::TooLong { stick_out, length, typed: true } => {
                format!("The stick-out {} is longer than the tool outside the holder, {} (flutes and shank together).", l(stick_out), l(length))
            }
            Self::TooLong { stick_out, length, typed: false } => format!(
                "The stored stick-out {} is longer than the tool outside the holder, {}: the collision check takes the holder too high. Type the stick-out.",
                l(stick_out),
                l(length)
            ),
        }
    }
}

/// The length of the tool outside the holder, when the form states one.
fn outside(t: &ToolUi) -> Option<f64> {
    Some(t.flute_len + t.shank_len).filter(|l| l.is_finite() && *l > 0.0)
}

fn worked_out(typed: Option<(f64, f64)>, stored: Option<Stored>, length: f64) -> f64 {
    match (typed, stored) {
        (Some((m, at)), _) if (length - at).abs() <= SAME => m,
        (Some((m, _)), _) => m.min(length),
        (None, Some(s)) if s.same_holder && (length - s.length).abs() <= SAME => s.stick_out,
        (None, Some(s)) if (s.stick_out - s.length).abs() > SAME => s.stick_out.min(length),
        (None, _) => length,
    }
}

impl State {
    fn stored_stick_out(&self, name: &str, d: &ToolProfileUi) -> Option<Stored> {
        let e = model::find_by_name(&self.world, name)?;
        let t = model::tool_of(&self.world, &e)?;
        let body = tool_body::body_of(&self.world, &e)?;
        let stick_out = body.library.as_ref()?.projection;
        let same_holder = d.library.as_deref().is_some_and(|pick| self.holder_pick_landed(name, pick, Some(&body)));
        Some(Stored { stick_out, length: t.flute_len + t.shank_len, same_holder })
    }

    /// Work the stick-out of the draft in `tool_profile_ui` out again for the
    /// length in `tool_ui`. A number in the field that the draft did not put
    /// there is the user's.
    pub(crate) fn settle_stick_out(&mut self) {
        if self.tool_profile_ui.library.is_none() {
            return;
        }
        let Some(length) = outside(&self.tool_ui) else { return };
        let stored = self.stored_stick_out(&self.tool_ui.name, &self.tool_profile_ui);
        let d = &mut self.tool_profile_ui;
        if d.stick.shown.is_some_and(|s| (s - d.projection).abs() > 1e-9) {
            d.stick.typed = Some((d.projection, length));
        }
        d.projection = worked_out(d.stick.typed, stored, length);
        d.stick.shown = Some(d.projection);
    }

    /// What the page says about the stick-out `d` of the tool `t`.
    #[must_use]
    pub(crate) fn stick_out_word(&self, t: &ToolUi, d: &ToolProfileUi) -> Option<StickOutWord> {
        d.library.as_ref()?;
        let length = outside(t)?;
        let stored = self.stored_stick_out(&t.name, d);
        let to = d.projection;
        if to > length + SAME {
            return Some(StickOutWord::TooLong { stick_out: to, length, typed: d.stick.typed.is_some() });
        }
        let measured = d.stick.typed.map(|(m, _)| m).or(stored.map(|s| s.stick_out).filter(|p| stored.is_some_and(|s| (p - s.length).abs() > SAME)));
        match measured {
            Some(from) => (from > length + SAME).then_some(StickOutWord::Lowered { from, to }),
            None => stored.filter(|s| (s.length - length).abs() > SAME).map(|_| StickOutWord::Follows(to)),
        }
    }
}

/// How high the holder of a tool stands, and how long the tool is, before and
/// after the one Apply of the editor (`run_library_tool_apply`).
#[derive(Clone, Debug)]
pub(crate) struct Standing {
    length: f64,
    lengths: (f64, f64),
    /// The foot of the holder above the tip; `None` without a body.
    foot: Option<f64>,
    /// The stick-out is the user's number (a library holder).
    library: bool,
    stack: Option<Vec<camcraft_app::schema::AssemblyLink>>,
    /// The holder that the machine gave the tool, when it still has it.
    assumed: Option<HolderRef>,
}

impl Standing {
    /// `step` puts the machine's holder at the length of the tool: it stays an
    /// assumed one, and the checks keep its minimum envelope (#828).
    pub(crate) fn keeps_assumed(&self, state: &State, step: &CommandKind) -> bool {
        let CommandKind::SetToolHolder { name, entry, gauge: Some(gauge), projection: Some(at) } = step else { return false };
        let length = model::find_by_name(&state.world, name).and_then(|e| model::tool_of(&state.world, &e)).map(|t| t.flute_len + t.shank_len);
        self.assumed.as_ref().is_some_and(|r| r.entry == *entry && (r.gauge_len - gauge).abs() <= SAME) && length.is_some_and(|l| (l - at).abs() <= SAME)
    }
}

impl State {
    pub(crate) fn standing(&self, e: &Entity) -> Option<Standing> {
        let t = model::tool_of(&self.world, e)?;
        let body = tool_body::body_of(&self.world, e);
        Some(Standing {
            length: t.flute_len + t.shank_len,
            lengths: (t.flute_len, t.shank_len),
            foot: body.as_ref().and_then(|b| b.profile()).map(|p| p.bottom()),
            library: body.as_ref().is_some_and(|b| b.library.is_some()),
            assumed: body.filter(|b| b.machine_default).and_then(|b| b.library),
            stack: camcraft_app::tool_assembly::assembly_of(&self.world, e).map(|a| a.0),
        })
    }

    /// Why the landed edit leaves the holder where the collision check would
    /// take it too high: above the end of the tool, or where the component
    /// stack no longer has it. An older document that has it already, and an
    /// edit that does not touch these lengths, pass.
    pub(crate) fn holder_left_behind(&self, name: &str, was: &Standing, e: &Entity) -> Option<String> {
        let now = self.standing(e)?;
        let u = self.units();
        let l = |v: f64| format!("{} {}", units::len(v, u, 3), u.suffix());
        let moved = (now.length - was.length).abs() > SAME;
        if now.stack.is_some() && now.stack == was.stack && now.lengths != was.lengths {
            let t = model::tool_of(&self.world, e)?;
            let table = camcraft_app::tool_assembly::components(&self.world);
            let of = camcraft_app::tool_assembly::derive(name, &t, now.stack.as_deref().unwrap_or_default(), &table).ok();
            if of.is_some_and(|d| (d.tool.flute_len, d.tool.shank_len) != now.lengths) {
                return Some(format!("the flute length and the shank length of {name} come from its component stack: change them there, or detach the stack first"));
            }
        }
        let foot = now.foot.filter(|f| *f > now.length + SAME)?;
        let before = was.foot.is_some_and(|f| f > was.length + SAME);
        let raised = was.foot.is_none_or(|f| foot > f + SAME);
        // A body or a stack that is put in now states its own place.
        let ours = if now.library { moved || raised } else { moved && !before && !raised };
        ours.then(|| format!("the holder of {name} would start {} above the tip, but the tool is only {} long outside the holder (flutes and shank together)", l(foot), l(now.length)))
    }
}

#[cfg(test)]
#[path = "state_stick_out_tests.rs"]
mod tests;
