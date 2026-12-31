//! What the post says of a tip-formed tool (#3372): a tapered mill with
//! a flat or ball tip ([`crate::taper`]) and a form mill
//! ([`crate::form_mill`]). The G-code words do not change; the program
//! comment and the controller tool table carry the tip data, and
//! control cutter compensation is refused by name.
//!
//! Provenance: our own design, from the RS-274 / ISO 6983 meaning of
//! G41/G42 (the control offsets the programmed contour by the one radius
//! its tool table holds). No vendor source or file consulted.

use crate::taper::TaperTip;
use crate::tools::{Tool, ToolKind};

/// Why control cutter compensation cannot ride this tool, `None` when it
/// can: a form mill, or a tapered mill with a flat or ball tip. The
/// control applies one radius from its tool table, and for a
/// tip-formed tool that radius is not the radius that cuts the contour,
/// so the controller would offset the part by the wrong amount. Wear
/// compensation stays open: the computer walks the cutter-centre path
/// and the register holds only the wear delta.
#[must_use]
pub fn control_comp_refusal(t: &Tool) -> Option<String> {
    let what = if t.kind == ToolKind::FormMill {
        "is a form mill".to_owned()
    } else if crate::taper::is_unread_tip(t) {
        format!("has a {} tip", t.tip_form)
    } else {
        return None;
    };
    Some(format!(
        "{what}: control cutter compensation applies one radius from the tool table, and this \
         tool does not cut the contour at half its diameter - choose In computer or Wear compensation"
    ))
}

/// The tip data the program comment and the post dump write. Empty
/// text and 0 write nothing, so every other tool posts as before.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TipComment {
    /// "flat" or "ball" on a tip-formed taper, else "".
    pub form: &'static str,
    /// A flat tip's diameter in mm, else 0. The tip radius (a flat
    /// tip's corner or a ball tip's ball) is the tool's `corner_r`,
    /// which the comment already writes.
    pub diameter: f64,
    /// A form mill's preset name ("Roundover", ...), or "drawn" for an
    /// outline drawn by hand; "" on every other kind.
    pub preset: &'static str,
}

/// The tip data of `t` for the program comment.
#[must_use]
pub fn tip_comment(t: &Tool) -> TipComment {
    if t.kind == ToolKind::FormMill {
        let preset = t.form.as_ref().and_then(|f| f.preset).map_or("drawn", |p| p.name());
        return TipComment { preset, ..TipComment::default() };
    }
    if !crate::taper::is_unread_tip(t) {
        return TipComment::default();
    }
    let diameter = if t.tip_form == TaperTip::Flat && t.tip_diameter.is_finite() && t.tip_diameter > 0.0 {
        t.tip_diameter
    } else {
        0.0
    };
    TipComment { form: t.tip_form.word(), diameter, preset: "" }
}
