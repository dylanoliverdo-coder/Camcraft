//! A rapid that holds A and C in the non-RTCP trunnion pass (#6273).
//! Provenance: our own design note `docs/decisions/6273-joint-mode-held-rapid.md`
//! from the RS-274 G0 (each axis may move at its own speed) and G93 semantics
//! and the clean-room XYZAC model of `crate::kinematics`; no vendor material.
//!
//! A control with no tool-tip control runs a G0 on its own machine axes,
//! each at its own speed: a dogleg that stays in the machine-axis box of
//! the move's two ends. With A and C held, the machine-to-part map is
//! affine, so that box maps onto a box in the part frame, which the eight
//! corners bound. Under a turned table it leaves the part-frame box of the
//! two ends, the box that a rapid proof in the part frame (#6264) covers.
//! So each held rapid is one of three:
//! - proved: every corner lies in the part-frame box (an untilted table, a
//!   move on one machine axis): it stays a G0;
//! - timed: the script declares `trunnionTimedTurns` and the machine states
//!   a rate for each axis it moves: a straight G93 move at those rates;
//! - refused by name, never posted as a G0 that may leave the box.

use super::g93::{solve_g93_solved_moves, AxisSpeedLimits, G93Decision, G93Options, G93Timing};
use crate::kinematics::{forward_part, AcTrunnionConfig, MachinePose, SolvedMove};

/// How far (mm) a corner may stand outside the part-frame box and count as in it.
const BOX_TOL_MM: f64 = 1e-6;

/// The G93 decision of each of `solved` (same order), with each held rapid
/// proved, timed or refused.
pub(super) fn g93_feeds(
    cfg: &AcTrunnionConfig,
    solved: &[SolvedMove],
    limits: &AxisSpeedLimits,
    opts: &G93Options,
) -> Result<Vec<(usize, G93Decision)>, String> {
    let feeds = solve_g93_solved_moves(solved, limits, opts).map_err(|e| e.to_string())?;
    solved
        .iter()
        .zip(feeds)
        .map(|(seg, (j, decision))| {
            let turns = (seg.to.a_deg - seg.from.a_deg).abs() > opts.ang_eps_deg
                || (seg.to.c_deg - seg.from.c_deg).abs() > opts.ang_eps_deg;
            if decision != G93Decision::Rapid || turns {
                return Ok((j, decision));
            }
            let out = excursion(cfg, seg)?;
            if out <= BOX_TOL_MM {
                return Ok((j, decision));
            }
            let what = held(cfg, seg, out);
            if !opts.time_turning_rapids {
                return Err(format!(
                    "{what}, which no rapid proof covers - declare trunnionTimedTurns in the post script so the pass times it as a straight G93 move, or post with RTCP"
                ));
            }
            timed(seg, limits, opts).map(|t| (j, G93Decision::Feed(t))).map_err(|axis| {
                format!(
                    "{what}, and the machine states no {axis} rate (max_normal_speed) to time it as a straight G93 move - state the rate, or post with RTCP"
                )
            })
        })
        .collect()
}

/// The refusal's description of the held rapid `seg`.
fn held(cfg: &AcTrunnionConfig, seg: &SolvedMove, out: f64) -> String {
    let p = |v: [f64; 3]| format!("{:.4}, {:.4}, {:.4}", v[0], v[1], v[2]);
    format!(
        "the rapid from tip ({}) to ({}) holds A {:.4} {} {:.4} under a turned table and moves two or more machine axes: a G0 that runs each axis at its own speed (a dogleg) can leave the part-frame box of its two ends by {out:.4} mm",
        p(seg.tip_from),
        p(seg.tip_to),
        seg.from.a_deg,
        cfg.c.name,
        seg.from.c_deg
    )
}

/// How far (mm) the machine-axis box of `seg`'s ends reaches outside the
/// part-frame box of its ends, A and C held at `seg.from`'s.
fn excursion(cfg: &AcTrunnionConfig, seg: &SolvedMove) -> Result<f64, String> {
    let tip = |xyz: [f64; 3]| {
        forward_part(cfg, MachinePose { xyz, a_deg: seg.from.a_deg, c_deg: seg.from.c_deg })
            .map(|p| p.tip)
            .map_err(|e| e.to_string())
    };
    let (a, b) = (tip(seg.from.xyz)?, tip(seg.to.xyz)?);
    let (lo, hi) = ([0, 1, 2].map(|k| a[k].min(b[k])), [0, 1, 2].map(|k| a[k].max(b[k])));
    let (m0, m1) = (seg.from.xyz, seg.to.xyz);
    let mut out = 0.0_f64;
    for n in 0..8_usize {
        let corner = [0, 1, 2].map(|k| if n & (1 << k) == 0 { m0[k] } else { m1[k] });
        let t = tip(corner)?;
        for k in 0..3 {
            out = out.max(lo[k] - t[k]).max(t[k] - hi[k]);
        }
    }
    Ok(out)
}

/// `seg` timed as a straight move by the stated linear rates; the name of
/// a moving axis with no stated rate otherwise.
fn timed(seg: &SolvedMove, limits: &AxisSpeedLimits, opts: &G93Options) -> Result<G93Timing, &'static str> {
    let mut dt = 0.0_f64;
    for (k, name) in ["X", "Y", "Z"].into_iter().enumerate() {
        let d = (seg.to.xyz[k] - seg.from.xyz[k]).abs();
        if d <= opts.pos_eps_mm {
            continue;
        }
        let v = limits.linear_mm_per_min[k].filter(|v| v.is_finite() && *v > 0.0).ok_or(name)?;
        dt = dt.max(d / v);
    }
    let ds = [0, 1, 2].map(|k| seg.tip_to[k] - seg.tip_from[k]);
    let f = if dt > 0.0 { (1.0 / dt).clamp(opts.f_min, opts.f_max) } else { opts.f_max };
    Ok(G93Timing {
        ds_tip_mm: (ds[0] * ds[0] + ds[1] * ds[1] + ds[2] * ds[2]).sqrt(),
        dt_cut_min: 0.0,
        dt_lim_min: dt,
        dt_min: dt,
        f_inv_min: f,
    })
}
