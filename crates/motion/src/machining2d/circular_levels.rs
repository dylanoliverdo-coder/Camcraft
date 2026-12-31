//! Circular depth ladders. Provenance: the clean-room paraboloid in
//! `circular.rs` and the common maximum-axial-depth cut-level law.

use super::{CircularParams, GenError, PassStart};
use super::super::equal_steps::{cut_levels_for, ladder_stepdown};
use super::super::arcs::Seg;
use super::super::levels::{Cert, Motion, WalkState, cut_levels, stock_over, walk_one_level};
use crate::cl::PathBuilder;
use crate::entry::Entry3D;
use crate::geo2d::Point2;
use crate::links::{Link, Links};

pub(super) const KEEP_DOWN_LIFTS: &str = "links: the Keep down level link of this vault lifts to the retract plane - \
    the transition can open a new column over the core inside the ring, and it starts above that core";

/// The links of an Auto vault (#9237). A vault with a set Pass start gets one
/// limit (#9269), and each other job keeps its own.
///
/// A turn of a helix drops one stepdown at most, in the entry, in the
/// transition, and where a helix stands in for another entry. A transition
/// that can open a new column does not stay down: from the floor of the level
/// above, its first turn is already inside the core.
pub(super) fn vault_links(p: &CircularParams) -> Links {
    let mut links = p.links;
    if !p.vault {
        return links;
    }
    let steep = |pitch: f64| !(pitch > 0.0 && pitch <= p.stepdown);
    if p.pass_start != PassStart::Auto {
        // #9269: no level opened the core of the ring under a Helix transition
        // after a different entry, so each of its turns drops at most one
        // stepdown (the rule of #8835).
        if p.entry != Entry3D::Helix && links.transition == Some(Entry3D::Helix) && steep(links.helix_pitch) {
            links.helix_pitch = p.stepdown;
        }
        return links;
    }
    if steep(links.helix_pitch) {
        links.helix_pitch = p.stepdown;
    }
    if steep(links.approach.entry_pitch(p.helix_radius)) {
        (links.approach.helix_angle, links.approach.helix_pitch) = (0.0, p.stepdown);
    }
    let along_the_ring = links.transition == Some(Entry3D::Ramp);
    if links.level == Link::KeepDown && opens_a_column(p) && !along_the_ring {
        links.level = Link::Retract;
    }
    links
}

/// Can the transition fly a helix: the Helix transition, or the helix that
/// stands in for a tool that is not centre-cutting?
fn opens_a_column(p: &CircularParams) -> bool {
    p.links.transition.is_some_and(|t| t == Entry3D::Helix || !p.links.approach.center_cutting)
}

pub(super) fn stock_top(p: &CircularParams) -> f64 {
    let a = &p.links.approach;
    a.entry_top(p.top_z).max(a.stock_top.unwrap_or(p.top_z))
}

/// Forced orders make no assumption about the material a neighboring
/// ring removed. Take full ladders to the band's floor. Material over
/// Top Z gets its own ladder, also bounded by the maximum stepdown. The
/// rim ring of an Auto vault takes that ladder too (#9237).
pub(super) fn ring_levels(p: &CircularParams, k: usize, rho: f64) -> Result<Vec<f64>, GenError> {
    let a = &p.links.approach;
    let r = p.tool_diameter * 0.5;
    let floor = if p.vault { p.bowl_z((rho + r).min(p.radius)) } else { p.bottom_z };
    let over = stock_over(p.top_z, Some(stock_top(p)), 1e-9 * p.top_z.abs().max(1.0));
    if p.pass_start != PassStart::Auto || (p.vault && k == 0 && over) {
        let top = stock_top(p);
        let mut zs = if top > p.top_z {
            cut_levels(top, p.top_z, ladder_stepdown(a, top, p.top_z, p.stepdown))?
        } else { Vec::new() };
        if floor < p.top_z || (!p.vault && zs.is_empty()) {
            zs.extend(cut_levels(p.top_z, floor, ladder_stepdown(a, p.top_z, floor, p.stepdown))?);
        }
        return Ok(zs);
    }
    // Auto keeps the outer neighbor's floor as a level of each inner
    // vault band (#2004). That floor is not the first cut: the core
    // inside the outer ring still stands at Top Z, so the band steps
    // down to the floor (#9237). Drop air levels at the rim.
    let zs = if !p.vault || k == 0 {
        cut_levels_for(p.top_z, a, floor, p.stepdown)?
    } else {
        let prev = p.bowl_z((rho + p.stepover + r).min(p.radius));
        let mut zs = steps_down_to(p, prev)?;
        let below = levels_from(prev, floor, ladder_stepdown(a, prev, floor, p.stepdown))?;
        if let (Some(&last), Some(&first)) = (zs.last(), below.first()) {
            let tol = 1e-9 * p.top_z.abs().max(1.0);
            if (last - first).abs() <= tol {
                zs.pop();
            }
        }
        zs.extend(below);
        zs
    };
    Ok(if p.vault && !over { under_top(zs, p.top_z) } else { zs })
}

/// Planes from the top of the material down to `opening`, `opening`
/// included: the core the outer ring left. Stock over Top Z stands on that
/// core too, so it has its own steps, as in the forced orders (#9237).
fn steps_down_to(p: &CircularParams, opening: f64) -> Result<Vec<f64>, GenError> {
    let a = &p.links.approach;
    let top = stock_top(p);
    let mut zs = if top > p.top_z {
        cut_levels(top, p.top_z, ladder_stepdown(a, top, p.top_z, p.stepdown))?
    } else {
        Vec::new()
    };
    if p.top_z > opening {
        zs.extend(cut_levels(p.top_z, opening, ladder_stepdown(a, p.top_z, opening, p.stepdown))?);
    }
    Ok(zs)
}

/// The plunge height under a ring's first level. In an Auto vault a helix can
/// open a new column there (#9237): the Helix transition, or the helix that
/// stands in for a tool that is not centre-cutting. The column reaches over the
/// core inside the ring, which stands one level higher than the ring's own
/// floor. The helix starts over that core, not a Ramp entry's 0.1 mm over
/// the floor.
fn lower_plunge_height(p: &CircularParams, set: f64) -> f64 {
    if p.pass_start != PassStart::Auto || !p.vault || !opens_a_column(p) {
        return set;
    }
    set.max(p.stepdown + 0.1)
}

/// One ring down its ladder, each level under the first with
/// [`lower_plunge_height`].
pub(super) fn walk_ring(
    b: &mut PathBuilder,
    p: &CircularParams,
    pass: &[Vec<Point2>],
    runs: &[Vec<Seg>],
    zs: &[f64],
    m: &mut Motion,
    cert: Option<&Cert<'_>>,
) {
    let set = m.links.approach.plunge_height;
    let mut ws = WalkState::new(m.top_z);
    for &z in zs {
        walk_one_level(b, z, pass, Some(runs), m, cert, cert, None, &mut ws);
        m.links.approach.plunge_height = lower_plunge_height(p, set);
    }
    m.links.approach.plunge_height = set;
    ws.finish(b, m);
}

/// An inner vault ring's ladder: the plane `top` (the previous ring's
/// floor, where this ring's new strip opens) and then the shared
/// [`cut_levels`] below it - the ladder this ring has always cut. A span
/// of zero or less is the one plane at `bottom`, as `cut_levels` says.
pub(super) fn levels_from(top: f64, bottom: f64, stepdown: f64) -> Result<Vec<f64>, GenError> {
    let below = cut_levels(top, bottom, stepdown)?;
    if top - bottom <= 0.0 {
        return Ok(below);
    }
    Ok(std::iter::once(top).chain(below).collect())
}

/// The vault planes strictly under Top Z (a plane at Top Z removes
/// nothing, #2004); `1e-9` of the span absorbs the bowl's float noise.
pub(super) fn under_top(zs: Vec<f64>, top: f64) -> Vec<f64> {
    let tol = 1e-9 * top.abs().max(1.0);
    zs.into_iter().filter(|&z| z < top - tol).collect()
}
