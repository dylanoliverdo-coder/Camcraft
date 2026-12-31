//! #7211: what a milling pass really bites, read from the stock that the
//! operations ahead leave, so that the spindle-power estimate charges the
//! material a pass removes and not a full stepdown slot.
//! Provenance: our own derivation on the program sim's column grid
//! (`camcraft_sim::stock_sim`); the power relation stays
//! `crate::cutting`'s (public handbook relations: Kienzle kc at the mean
//! chip of the radial engagement). No vendor material.
//!
//! The law. A pass is charged two shares, each at the mean chip of its
//! own radial width (a thinner bite has a thinner chip and a higher kc):
//!
//! - the floor: the op's own width (`crate::cutting::engagement`) times
//!   the deepest column that the op's own moves lower in the grid that the
//!   operations ahead leave (`rest::posted_plan`, the grid rest machining
//!   and verify read), never more than the nominal depth;
//! - the wall skin that the grid cannot resolve: the thickest stock to
//!   leave ahead over this op's own, plus one cell, at most the op's own
//!   width, standing the op's full nominal depth.
//!
//! The sum is never more than the nominal estimate. Each share keeps the
//! ceiling of its width (at one width and depth nothing bites more), so
//! the sum stays a ceiling of what the pass removes.
//!
//! Every read that fails - nothing cut ahead (the raw stock is the
//! prior), a grid that cannot be built, a path the column grid refuses, a
//! cut ahead that is suppressed and so not in the program (#9847) - keeps
//! the nominal ceiling. A refusal never acquits.

use flecs_ecs::prelude::World;

use crate::cl::Move;
use crate::cutting::{engagement, feed_of, tabulated, Power};
use crate::stock_sim::{self, Dexel, SimOp};
use crate::tools::{Tool, ToolKind, WorkMaterial};
use camcraft_tools::cutting;

/// What a pass bites in the stock ahead (the module law): `floor` mm of
/// depth at the op's own width, and a wall `skin` mm wide that stands the
/// op's nominal depth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bite {
    pub floor: f64,
    pub skin: f64,
}

/// The numbers one estimate is made of: nominal depth `ap` and width
/// `ae`, feed `vf`, tooth feed `fz`, tool diameter `d`.
struct Cut {
    ap: f64,
    ae: f64,
    vf: f64,
    fz: f64,
    d: f64,
}

impl Cut {
    fn of(p: &crate::operation::OpParams, tool: &Tool, rpm: f64) -> Option<Self> {
        if !tabulated(tool.kind) || tool.kind == ToolKind::Taper {
            return None;
        }
        if !(tool.diameter.is_finite() && tool.diameter > 0.0 && rpm.is_finite() && rpm > 0.0) {
            return None;
        }
        let z = tool.flutes?;
        let (ap, ae) = engagement(p, tool.diameter)?;
        let ap = ap.min(tool.flute_len);
        if !(ap.is_finite() && ap > 0.0 && ae.is_finite() && ae > 0.0) {
            return None;
        }
        let vf = feed_of(p)?;
        let fz = vf / (rpm * f64::from(z));
        Some(Cut { ap, ae, vf, fz, d: tool.diameter })
    }

    /// One share: `ae` wide, `ap` deep, at the mean chip of `ae`.
    fn share(&self, m: WorkMaterial, ae: f64, ap: f64) -> Option<Power> {
        let hm = cutting::mean_chip(self.fz, ae / self.d)?;
        let kc = cutting::kc(m.row(), hm);
        let kw = cutting::power_kw(ae, ap, self.vf, kc);
        let mrr = ae * ap * self.vf;
        (kw.is_finite() && mrr.is_finite()).then_some(Power { kw, mrr, kc })
    }
}

/// [`crate::cutting::power_of_rpm`] with the axial depth held to at most
/// `ap_cap` mm (`f64::INFINITY` = the op's own numbers). `None` = not
/// claimable (the module law of `crate::cutting`).
#[must_use]
pub fn power_capped(p: &crate::operation::OpParams, tool: &Tool, m: WorkMaterial, rpm: f64, ap_cap: f64) -> Option<Power> {
    let c = Cut::of(p, tool, rpm)?;
    if ap_cap.is_nan() {
        return None;
    }
    let ap = c.ap.min(ap_cap);
    if !(ap.is_finite() && ap > 0.0) {
        return None;
    }
    c.share(m, c.ae, ap)
}

/// The estimate of the module law for a pass that bites `bite`: the floor
/// and the skin share, each at its own mean chip, never more than the
/// nominal estimate. `kc` is the area-weighted kc of the two shares.
/// `None` = not claimable, or nothing bitten (keep the nominal).
#[must_use]
pub fn power_bitten(p: &crate::operation::OpParams, tool: &Tool, m: WorkMaterial, rpm: f64, bite: Bite) -> Option<Power> {
    let c = Cut::of(p, tool, rpm)?;
    let nominal = c.share(m, c.ae, c.ap)?;
    if !(bite.floor.is_finite() && bite.skin.is_finite()) {
        return None;
    }
    let floor = bite.floor.clamp(0.0, c.ap);
    let skin = bite.skin.clamp(0.0, c.ae);
    let (mut kw, mut mrr, mut force) = (0.0, 0.0, 0.0);
    for (ae, ap) in [(c.ae, floor), (skin, c.ap)] {
        if ae > 0.0 && ap > 0.0 {
            let s = c.share(m, ae, ap)?;
            kw += s.kw;
            mrr += s.mrr;
            force += s.kc * s.mrr;
        }
    }
    if !(mrr.is_finite() && mrr > 0.0 && kw.is_finite()) {
        return None;
    }
    let q = Power { kw, mrr, kc: force / mrr };
    Some(if q.kw < nominal.kw { q } else { nominal })
}

/// What `op`'s `moves` bite in the stock that the operations ahead of
/// `name` leave (the module law), or `None` where it cannot be read
/// (keep the nominal).
#[must_use]
pub fn bitten(world: &World, name: &str, op: &crate::schema::Operation, tool: &Tool, moves: &[Move]) -> Option<Bite> {
    if !(tool.diameter.is_finite() && tool.diameter > 0.0) || moves.is_empty() {
        return None;
    }
    if crate::operation::distrusts_carried_prior(world, name, op.setup.as_deref()).unwrap_or(true) {
        return None;
    }
    let r = tool.diameter * 0.5;
    let plan = crate::rest::posted_plan(world, name, op.setup.as_deref(), r).ok()??;
    let before = plan.simulate().ok()?;
    let corner = stock_sim::bull_corner(tool).ok()?;
    let atom = SimOp { moves, radius: r, ball: tool.kind == ToolKind::BallNose, cone: None, corner };
    let floor = deepest_lowering(&before, &atom)?;
    let own = crate::operation::stock_to_leave_of(&op.params);
    let own = if own.is_finite() { own.max(0.0) } else { 0.0 };
    let skin = (plan.leave() - own).max(0.0) + before.cell;
    (floor.is_finite() && skin.is_finite()).then_some(Bite { floor, skin })
}

/// The most that `atom` lowers any column of `before`, mm; `None` when the
/// column grid refuses the path.
fn deepest_lowering(before: &Dexel, atom: &SimOp<'_>) -> Option<f64> {
    let mut after = before.clone();
    stock_sim::simulate(&mut after, std::slice::from_ref(atom)).ok()?;
    let deepest = before
        .tops()
        .zip(after.tops())
        .map(|(b, a)| b - a)
        .filter(|d| d.is_finite())
        .fold(0.0, f64::max);
    Some(deepest)
}
