//! The lathe control point at post time (#630): which operations post
//! a nose-centre path, which nose contacts their cut needs, whether the
//! tool's orientation can present them, and the converted path.
//!
//! The toolpath the generator caches stays the nose-centre truth - the
//! verifier, the stock sim and the gouge laws judge it unchanged. Only
//! the stream handed to the post is converted, here, once, for every
//! lathe script: [`crate::post::nose_tip`] does the geometry.
//!
//! The contacts per operation family (the module law of
//! `camcraft_tools::orientation`): an outside turn rides diameters
//! from the -X side of the nose; facing cuts the free-end face from
//! its -Z side and runs inward, leading with -X; boring rides the
//! hole wall from the +X side. An orientation whose nose cannot
//! present every contact is refused by name, listing the ones that
//! fit - never posted as a cut that rubs or a tip touched off on the
//! wrong corner. Threading and form gauges are not nose-centre paths
//! (a V, a crown) and are posted as they always were.
//!
//! Grooving and parting (#641): the blade kernels' CL is the middle of
//! the tip edge, and a blade is touched off on a CORNER of it
//! (LinuxCNC Lathe User Information 4.2). The posted path is the CL
//! moved along Z by half the blade's width toward the corner its
//! orientation names (`orientation::blade_corner`; the tip line is
//! already the CL's radius, so X does not move). A code that states no
//! OD blade is refused by name.
//!
//! The way along the bar (#8351): an insert leads with the Z side its
//! orientation presents - 2 and 3 with -Z, so they cut toward the
//! chuck; 1 and 4 with +Z. [`cut_way`] gives the generator that way,
//! and [`checked_lead`] reads the posted path itself: a feed that runs
//! along Z without moving off the material leads with that Z side, and
//! a path whose lead the orientation cannot present is refused by name.
//!
//! Provenance: LinuxCNC Lathe User Information (control point and
//! tool orientation, public docs); behaviour of PathPilot's own
//! orientation refusal, read as a syntax/behaviour reference only.
//! Our own design otherwise.

use std::borrow::Cow;

use crate::cl::{MoveKind, Toolpath};
use crate::operation::OpParams;
use crate::orientation::{self, Contact};
use crate::tools::{Tool, ToolKind};

/// The nose contacts an operation's cut needs, or None when the
/// operation does not post a nose-centre path at all.
#[must_use]
pub fn nose_contacts(params: &OpParams, tool: &Tool) -> Option<&'static [Contact]> {
    if !matches!(tool.kind, ToolKind::Turning | ToolKind::Bore) {
        return None;
    }
    match params {
        OpParams::Facing { .. } => Some(&[Contact::MinusZ, Contact::MinusX]),
        OpParams::ProfileRough { .. }
        | OpParams::ProfileFinish { .. }
        | OpParams::Chamfering { .. }
        | OpParams::TaperTurning { .. }
        | OpParams::MultiPassTurning { .. } => Some(&[Contact::MinusX]),
        OpParams::BoringTurning { .. } => Some(&[Contact::PlusX]),
        _ => None,
    }
}

/// The orientation `tool` posts `params` with, or a refusal by name
/// when its nose cannot present the cut's contacts. Ok(None) for an
/// operation that posts no nose centre.
pub fn checked_orientation(params: &OpParams, tool_name: &str, tool: &Tool) -> Result<Option<u8>, String> {
    let Some(need) = nose_contacts(params, tool) else { return Ok(None) };
    let Some(q) = tool.lathe_orientation().filter(|q| orientation::is_valid(*q)) else {
        return Err(format!("tool '{tool_name}' states no lathe orientation (1-9) - set it in the tool editor"));
    };
    if need.iter().all(|c| orientation::covers(q, *c)) {
        return Ok(Some(q));
    }
    let needs: Vec<String> = need.iter().map(ToString::to_string).collect();
    let fit: Vec<String> = orientation::fitting(need).iter().map(ToString::to_string).collect();
    Err(format!(
        "a {} cut needs the {} nose contact{}, which call for orientation [{}]; tool '{tool_name}' is orientation {q} - \
         set the tool's orientation to match how it is mounted, or pick a tool that is",
        params.kind(),
        needs.join(" and "),
        if need.len() > 1 { "s" } else { "" },
        fit.join(", "),
    ))
}

/// Which way along the bar `tool` cuts a nose ride (#8351): toward the
/// chuck when its orientation presents the -Z contact (2, 3 and the
/// codes that present both), away from it when it presents only +Z
/// (1, 4, 5). A code outside 1-9 reads as toward the chuck; the post
/// refuses it by name.
#[must_use]
pub fn cut_way(tool: &Tool) -> crate::turning::CutWay {
    match tool.lathe_orientation().filter(|q| orientation::is_valid(*q)) {
        Some(q) if !orientation::covers(q, Contact::MinusZ) && orientation::covers(q, Contact::PlusZ) => {
            crate::turning::CutWay::AwayFromChuck
        }
        _ => crate::turning::CutWay::TowardChuck,
    }
}

/// How far (mm) a feed must run along Z, and may at most move off the
/// material, to lead with a Z side: the lathe posts' half-micron.
const LEAD_EPS: f64 = 0.0005;

/// The Z contacts the cuts of `path` lead with (#8351): a feed that runs
/// along Z by more than [`LEAD_EPS`] and does not move off the material
/// (outward on an OD ride, toward the axis in a bore) pushes that Z side
/// of the nose into the cut. A rapid, a radial lead, a lift-off lead and
/// a feed in air lead with no Z side. Air is, outside, at or beyond the
/// rapids' largest radius or `od_air` (the setup stock's swept radius
/// plus the nose radius), whichever is less: a pick's feed above the
/// bar but under the rapids is air, as it is on main; in a bore, at or
/// inside the centred bar's radius.
///
/// Known holes, none a loss against main (which has no lead check): a
/// feed that moves outward is exempt as a lift-off, so a +Z cut up a
/// cone that grows toward the free end reads as one; and a path with no
/// rapid reads every feed as air.
fn leading_contacts(path: &Toolpath, origin: [f64; 3], inside: bool, od_air: Option<f64>) -> Vec<Contact> {
    let radius = |p: crate::geometry::Point3| (p.x - origin[0]).hypot(p.y - origin[1]);
    let rapids = path.moves.iter().filter(|m| m.kind == MoveKind::Rapid).flat_map(|m| [radius(m.from), radius(m.to)]);
    let air = if inside {
        rapids.fold(f64::INFINITY, f64::min)
    } else {
        let top = rapids.fold(f64::NEG_INFINITY, f64::max);
        od_air.filter(|a| a.is_finite()).map_or(top, |a| top.min(a))
    };
    let in_air = |r: f64| if inside { r <= air + LEAD_EPS } else { r >= air - LEAD_EPS };
    let (mut plus, mut minus) = (false, false);
    for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        let (r0, r1) = (radius(m.from), radius(m.to));
        let dz = m.to.z - m.from.z;
        let off = if inside { r0 - r1 } else { r1 - r0 };
        if dz.abs() > LEAD_EPS && off <= LEAD_EPS && !(in_air(r0) && in_air(r1)) {
            plus |= dz > 0.0;
            minus |= dz < 0.0;
        }
    }
    [(plus, Contact::PlusZ), (minus, Contact::MinusZ)].into_iter().filter(|(on, _)| *on).map(|(_, c)| c).collect()
}

/// Whether `params` is a nose ride along the bar that cuts the way the
/// insert leads (#8351): `Some(false)` on the outside (the profile and
/// contour kinds), `Some(true)` in a bore, `None` for every other kind.
#[must_use]
pub fn nose_ride_inside(params: &OpParams) -> Option<bool> {
    match params {
        OpParams::ProfileRough { .. }
        | OpParams::ProfileFinish { .. }
        | OpParams::Chamfering { .. }
        | OpParams::TaperTurning { .. }
        | OpParams::MultiPassTurning { .. } => Some(false),
        OpParams::BoringTurning { .. } => Some(true),
        _ => None,
    }
}

/// A refusal by name when the posted ride of a profile, contour or bore
/// cut leads with a Z side that orientation `q` cannot present (#8351):
/// a right-hand tool fed toward the free end cuts with its trailing
/// side. Facing and every cut that posts no nose centre pass. `od_air`
/// is the radius past which an OD feed is in air (the setup stock's
/// swept radius plus the nose radius), when the setup states a stock.
pub fn checked_lead(
    params: &OpParams,
    tool_name: &str,
    q: u8,
    path: &Toolpath,
    origin: [f64; 3],
    od_air: Option<f64>,
) -> Result<(), String> {
    let Some(inside) = nose_ride_inside(params) else { return Ok(()) };
    let Some(c) = leading_contacts(path, origin, inside, od_air).into_iter().find(|c| !orientation::covers(q, *c)) else {
        return Ok(());
    };
    let toward = if c == Contact::PlusZ { "away from the chuck" } else { "toward the chuck" };
    let fit: Vec<String> = orientation::fitting(&[c]).iter().map(ToString::to_string).collect();
    Err(format!(
        "this {} path feeds {toward}, which leads with the {c} nose contact and calls for orientation [{}]; tool \
         '{tool_name}' is orientation {q} and would cut with its trailing side - generate the operation again with \
         this tool, or set the tool's orientation to match how it is mounted",
        params.kind(),
        fit.join(", "),
    ))
}

/// Whether `params` posts a blade's tip edge (#641): grooving and
/// parting, cut with a grooving blade.
#[must_use]
pub fn is_blade_cut(params: &OpParams, tool: &Tool) -> bool {
    tool.kind == ToolKind::Groove
        && matches!(params, OpParams::GrooveRough { .. } | OpParams::GrooveFinish { .. } | OpParams::Part { .. })
}

/// The blade's touched-off corner as (orientation, Z shift in mm from
/// the middle of the tip edge), or a refusal by name when the code
/// states no OD blade or the width is no width. Ok(None) for a cut
/// that is not a blade's.
pub fn checked_blade_corner(params: &OpParams, tool_name: &str, tool: &Tool) -> Result<Option<(u8, f64)>, String> {
    if !is_blade_cut(params, tool) {
        return Ok(None);
    }
    let Some(q) = tool.lathe_orientation() else {
        return Err(format!("blade '{tool_name}' states no touched-off corner - set its lathe orientation in the tool editor"));
    };
    let Some(side) = orientation::blade_corner(q) else {
        let fit: Vec<String> = orientation::BLADE_FITTING.iter().map(ToString::to_string).collect();
        return Err(format!(
            "a {} plunges an OD blade toward the axis, touched off on a corner or the centre of its tip edge, which \
             call for orientation [{}]; blade '{tool_name}' is orientation {q} (an ID or face blade) - set the \
             orientation to the corner it was touched off on, or pick a blade that is",
            params.kind(),
            fit.join(", "),
        ));
    };
    let w = tool.width;
    if !w.is_finite() || w <= 0.0 {
        return Err(format!("blade '{tool_name}' has no usable width to find its corner by"));
    }
    Ok(Some((q, side * w * 0.5)))
}

/// The path the post is handed, and the orientation it was converted
/// for: the control-point path for a nose-centre operation, the
/// touched-off corner's path for a blade's (#641), the cached path
/// itself for every other one.
pub fn posted_path<'a>(
    params: &OpParams,
    tool_name: &str,
    tool: &Tool,
    path: &'a Toolpath,
    origin: [f64; 3],
) -> Result<(Cow<'a, Toolpath>, Option<u8>), String> {
    posted_path_in(params, tool_name, tool, path, origin, None)
}

/// [`posted_path`] in a setup whose stock sweeps `stock_r` (mm) about
/// the spindle: an OD feed past that radius plus the nose radius is air
/// to the lead check (#8351), a pick's feed above the bar included.
pub fn posted_path_in<'a>(
    params: &OpParams,
    tool_name: &str,
    tool: &Tool,
    path: &'a Toolpath,
    origin: [f64; 3],
    stock_r: Option<f64>,
) -> Result<(Cow<'a, Toolpath>, Option<u8>), String> {
    converted(params, tool_name, tool, path, origin, Some(stock_r))
}

/// The path the slides are driven along: [`posted_path_in`]'s
/// conversion to the control point with no lead check (#8351 review).
/// The stroke check judges this, so the way a ride leads (whose air
/// reading needs the setup's stock) can never turn the posted point
/// back into the nose centre. It refuses only where the post refuses
/// the same op whatever its stock: an orientation that cannot present
/// the cut, a blade with no corner, a nose with no radius.
pub fn control_point_path<'a>(
    params: &OpParams,
    tool_name: &str,
    tool: &Tool,
    path: &'a Toolpath,
    origin: [f64; 3],
) -> Result<(Cow<'a, Toolpath>, Option<u8>), String> {
    converted(params, tool_name, tool, path, origin, None)
}

/// The one conversion behind [`posted_path_in`] and
/// [`control_point_path`]; `lead` is the setup's swept stock radius for
/// the lead check, or None to skip that check.
fn converted<'a>(
    params: &OpParams,
    tool_name: &str,
    tool: &Tool,
    path: &'a Toolpath,
    origin: [f64; 3],
    lead: Option<Option<f64>>,
) -> Result<(Cow<'a, Toolpath>, Option<u8>), String> {
    if let Some((q, dz)) = checked_blade_corner(params, tool_name, tool)? {
        let posted = crate::post::nose_tip::control_point_path(path, (0.0, dz), origin)
            .map_err(|e| format!("the touched-off corner for orientation {q}: {e}"))?;
        return Ok((Cow::Owned(posted), Some(q)));
    }
    let Some(q) = checked_orientation(params, tool_name, tool)? else {
        return Ok((Cow::Borrowed(path), None));
    };
    let r = tool.nose_radius;
    if !r.is_finite() || r < 0.0 {
        return Err(format!("tool '{tool_name}' has no usable nose radius"));
    }
    if let Some(stock_r) = lead {
        checked_lead(params, tool_name, q, path, origin, stock_r.filter(|s| s.is_finite()).map(|s| s + r))?;
    }
    let (ox, oz) = orientation::tip_offset(q).unwrap_or((0.0, 0.0));
    let posted = crate::post::nose_tip::control_point_path(path, (r * ox, r * oz), origin)
        .map_err(|e| format!("the control point for orientation {q}: {e}"))?;
    Ok((Cow::Owned(posted), Some(q)))
}
