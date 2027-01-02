//! The cross holes' holder sweep (#84, #842, #119, #1053), moved out of
//! `drill_reach` so that module stays under the 400-line law (#9850
//! review, BLOCKER 3): the same law, the same readings, the same words -
//! only the home changed. What it sweeps and why is `drill_reach`'s own
//! header: the holder's face disc and footprint against the material
//! over the stock and the part, refused by name.
//!
//! Provenance: usable flute length versus hole depth and holder
//! clearance over the work are the machine-tool handbooks' drilling
//! practice; the swept-rectangle distance is textbook planar geometry
//! (convex hull, point-to-segment). Our own design notes; no vendor
//! material consulted.

use crate::cl::{Move, Toolpath};
use crate::geometry::Triangle;
use crate::machining2d::GenError;
use crate::tools::Tool;
use crate::units::{self, Unit};
use crate::verify::BodyBands;

use super::hull::holder_approach;
use super::{station, Band, stack_bands, TOL};

/// The widest material radius about the spindle origin `o` within the
/// Z band `z0..=z1`: each facet clipped to the band, read at the
/// clipped polygon's corners (the radius is convex, so no point inside
/// a facet stands further out than its corners). `None` when nothing
/// is there.
pub(super) fn band_r(facets: &[Triangle], o: (f64, f64), z0: f64, z1: f64) -> Option<f64> {
    let rad = |x: f64, y: f64| (x - o.0).hypot(y - o.1);
    let mut best: Option<f64> = None;
    for t in facets {
        let v = [t.a, t.b, t.c];
        if v.iter().any(|p| !p.is_finite()) {
            continue;
        }
        for i in 0..3 {
            let (p, q) = (v[i], v[(i + 1) % 3]);
            let mut take = |r: f64| best = Some(best.map_or(r, |b| b.max(r)));
            if p.z >= z0 && p.z <= z1 {
                take(rad(p.x, p.y));
            }
            for zp in [z0, z1] {
                if (p.z - zp) * (q.z - zp) < 0.0 {
                    let s = (zp - p.z) / (q.z - p.z);
                    take(rad(p.x + s * (q.x - p.x), p.y + s * (q.y - p.y)));
                }
            }
        }
    }
    best
}

/// Every move of the cross-drill chain (spindle frame) proven to keep
/// the holder clear of the material: the holder is a cylinder of
/// radius `hr` whose face stands `reach` behind the tip along the
/// move's tool axis. Per move, the Z band the holder occupies (both
/// ends of the move, both ends of the holder, its radius across the
/// axis) is measured against the widest part or stock (world facets,
/// spindle origin `origin`) within that band - so a holder riding
/// above the end face meets nothing, and a flange far away in Z does
/// not refuse a hole in a slim section. The XY rectangle the holder's
/// footprint sweeps must stay outside that radius. Anything else is
/// refused by name - the swing is not raised to make room (a holder
/// that wide wants a clearance the user sets, not one the kernel
/// invents). Issue #119: that corner-radius reading is kept for the
/// swings round the bar; a move on one station (along its hole line,
/// across it, or in Z) reads the material in the tube its holder sweeps
/// (`station`), so a box is met at its face, not its corner circle.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(in crate::operation) fn cross_holder(
    t: &Toolpath,
    part: &[Triangle],
    stock: Option<&[Triangle]>,
    origin: (f64, f64),
    tool: &Tool,
    body: Option<&BodyBands>,
    name: &str,
    unit: Unit,
) -> Result<(), GenError> {
    cross_holder_excess(t, part, stock, origin, tool, body, name, unit, 0.0)
}

/// [`cross_holder`] on a model `excess` coarser than promised (#1053):
/// grows station slabs, Z bands and measured radii by `band_growth(excess)`.
#[allow(clippy::too_many_arguments)]
pub(in crate::operation) fn cross_holder_excess(
    t: &Toolpath,
    part: &[Triangle],
    stock: Option<&[Triangle]>,
    origin: (f64, f64),
    tool: &Tool,
    body: Option<&BodyBands>,
    name: &str,
    unit: Unit,
    excess: f64,
) -> Result<(), GenError> {
    // #842: a body's bands each swept at their own face and radius (the
    // stack the other laws read); no body, the one holder cylinder.
    let (bands, what) = stack_bands(tool, body, name)?;
    if bands.is_empty() {
        return Ok(());
    }
    let grow = super::super::fidelity_law::band_growth(excess);
    let mat = station::material(part, stock, origin, excess);
    let cx = Swept { part, stock, origin, mat: &mat, grow, name, what, unit };
    for (i, m) in t.moves.iter().enumerate() {
        for b in &bands {
            band_clear(&cx, i, m, *b)?;
        }
    }
    Ok(())
}

/// What one cross-drill band is swept against, and how it is named.
struct Swept<'a> {
    part: &'a [Triangle],
    stock: Option<&'a [Triangle]>,
    origin: (f64, f64),
    mat: &'a station::Material,
    grow: f64,
    name: &'a str,
    what: &'a str,
    unit: Unit,
}

/// [`cross_holder`]'s law for move `i` and one band `b` of the stack.
fn band_clear(cx: &Swept<'_>, i: usize, m: &Move, b: Band) -> Result<(), GenError> {
    let Band { above: reach, r: hr, len: hl } = b;
    let (name, what, unit) = (cx.name, cx.what, cx.unit);
    let axis = m.axis.unwrap_or([0.0, 0.0, 1.0]);
    let az = axis[2].clamp(-1.0, 1.0);
    let across = hr * (1.0 - az * az).max(0.0).sqrt();
    let zs = [m.from.z, m.to.z].into_iter().flat_map(|z| [z + reach * az, z + (reach + hl) * az]);
    let (lo, hi) = zs.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), z| (lo.min(z), hi.max(z)));
    let (z0, z1) = (lo - across, hi + across);
    if !(z0.is_finite() && z1.is_finite()) {
        return Err(GenError::Invalid(format!(
            "cross-drill move {i}: tool {name}'s {what} position is not finite - its clearance cannot be proven"
        )));
    }
    if let Some((tube, face)) = station::on_station(m.from, m.to, axis, reach, hr) {
        let Some(need) = station::reach_in(cx.mat, tube) else { return Ok(()) };
        if face.is_nan() || need.is_nan() || face < need - TOL {
            let (zl, zh) = (tube.line.z - tube.hz, tube.line.z + tube.hz);
            return Err(GenError::Invalid(format!(
                "cross-drill move {i}: tool {name}'s {what} (dia. {}, {} {} behind the tip) stands \
                 {} {} out along its hole's line, inside material {} {} out on that line at Z \
                 {} to {} - the holder feeds into the stock or part (a collision); use a tool with a \
                 longer reach, or turn or face the material back first",
                units::len(2.0 * hr, unit, 3),
                units::len(reach, unit, 3),
                unit.suffix(),
                units::len(face, unit, 3),
                unit.suffix(),
                units::len(need, unit, 3),
                unit.suffix(),
                units::len(zl, unit, 3),
                units::len(zh, unit, 3)
            )));
        }
        return Ok(());
    }
    let facets = [Some(cx.part), cx.stock].into_iter().flatten();
    let Some(wide) = facets.filter_map(|f| band_r(f, cx.origin, z0 - cx.grow, z1 + cx.grow)).reduce(f64::max) else { return Ok(()) };
    let wide = wide + cx.grow;
    let got = holder_approach(m.from, m.to, axis, reach, hl, hr);
    if got.is_nan() || got < wide - TOL {
        return Err(GenError::Invalid(format!(
            "cross-drill move {i}: tool {name}'s {what} (dia. {}, {} {} behind the tip) passes \
             {} {} from the spindle, inside the stock's radius {} at Z {} to {} - \
             the holder sweeps the stock (a collision); use a longer tool, raise the clearance above the \
             end face, or turn the bar to size first",
            units::len(2.0 * hr, unit, 3),
            units::len(reach, unit, 3),
            unit.suffix(),
            units::len(got, unit, 3),
            unit.suffix(),
            units::len(wide, unit, 3),
            units::len(z0, unit, 3),
            units::len(z1, unit, 3)
        )));
    }
    Ok(())
}
