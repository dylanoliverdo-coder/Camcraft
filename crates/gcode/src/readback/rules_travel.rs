//! Rule `travel-limits`: every read move stays inside the stated stroke of each linear axis. End points and arc quarter points are judged (not chord points), with half an output step of slack at the stroke.
//! Provenance: clean-room, from RS-274/NGC (NISTIR 6556) G20/G21 output resolution and machine-tool handbook travel limits; arc extremes from circle geometry; CamCraft's own read-back contract (plan of #5761).

use camcraft_cl::cl::MoveKind;

use super::check::Cancelled;
use super::flatten::{arc_extremes, to_arr, Unit};
use super::report::{Finding, RuleId};
use super::space::Ctx;
use super::known::Known;

/// Half an output step of a `G21` program (step 0.001 mm), mm.
pub const HALF_STEP_MM_METRIC: f64 = 0.0005;
/// Half an output step of a `G20` program (step 0.0001 in = 0.00254 mm), mm.
pub const HALF_STEP_MM_INCH: f64 = 0.00127;

/// Half an output step of a program in `unit`, mm: the rounding of one written coordinate.
#[must_use]
pub const fn half_step(unit: Unit) -> f64 {
    match unit {
        Unit::Millimeters => HALF_STEP_MM_METRIC,
        Unit::Inches => HALF_STEP_MM_INCH,
    }
}

const AXES: [char; 3] = ['X', 'Y', 'Z'];

/// `Some(reason)` when the stated travel cannot be judged at all: no axis is stated, or a stated axis is not a range.
pub(crate) fn travel_unjudged(travel: &[Option<(f64, f64)>; 3]) -> Option<String> {
    if travel.iter().all(Option::is_none) {
        return Some("the machine states no travel".to_string());
    }
    for (a, t) in travel.iter().enumerate() {
        if let Some((lo, hi)) = t
            && !(lo.is_finite() && hi.is_finite() && lo <= hi)
        {
            let name = AXES.get(a).copied().unwrap_or('?');
            return Some(format!("the stated travel of {name} is not a range"));
        }
    }
    None
}

/// The walk of `travel-limits`. The caller has checked the travel with [`travel_unjudged`].
/// Returns `Some(reason)` when an axis was not judged: the machine states no stroke for it, or no
/// move of the program has a known value on it.
pub(crate) fn rules_travel(
    ctx: &Ctx<'_>,
    travel: &[Option<(f64, f64)>; 3],
    slack: f64,
    out: &mut Vec<Finding>,
) -> Result<Option<String>, Cancelled> {
    let mut known = Known::new(ctx.trace.klartext);
    let mut judged = [false; 3];
    let total = ctx.trace.moves.len();
    for (ti, r) in ctx.trace.moves.iter().enumerate() {
        if ti % 4096 == 0 && (ctx.cancel)() {
            return Err(Cancelled { done: ti, total });
        }
        let st = known.step(r, ctx.lines);
        if r.machine_frame {
            continue;
        }
        let Some(m) = ctx.trace.mv(ctx.prog, r) else { continue };
        for (j, k) in judged.iter_mut().zip(st.after) {
            *j |= k;
        }
        let mut points = vec![(to_arr(m.to), st.after)];
        if m.arc.is_some() && m.kind != MoveKind::Rapid && st.before.iter().all(|k| *k) {
            points.extend(arc_extremes(m).into_iter().map(|p| (p, [true; 3])));
        }
        if let Some(what) = points.iter().find_map(|(p, k)| outside(*p, *k, travel, slack)) {
            out.push(ctx.finding(RuleId::TravelLimits, r.line, &what));
        }
    }
    let unjudged = (0..3).find_map(|a| {
        let name = AXES.get(a).copied().unwrap_or('?');
        match (travel.get(a).copied().flatten(), judged.get(a).copied().unwrap_or(false)) {
            (None, _) => Some(format!("the machine states no travel for {name}")),
            (Some(_), false) => Some(format!("no move of the program has a known {name}")),
            (Some(_), true) => None,
        }
    });
    Ok(unjudged)
}

/// The message of the first known axis of `p` that lies past its stroke widened by `slack`.
fn outside(p: [f64; 3], known: [bool; 3], travel: &[Option<(f64, f64)>; 3], slack: f64) -> Option<String> {
    (0..3).find_map(|a| {
        let (lo, hi) = (*travel.get(a)?)?;
        let v = *p.get(a)?;
        let k = *known.get(a)?;
        let name = AXES.get(a).copied().unwrap_or('?');
        (k && (!v.is_finite() || v < lo - slack || v > hi + slack))
            .then(|| format!("{name}{v:.4} is past the {name} stroke {lo:.4}..{hi:.4}"))
    })
}
