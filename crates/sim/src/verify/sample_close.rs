//! Law (c) closes one move: the sample verdict, then the overhang
//! backstop, then one warning. Split from `sample_batch` so that file
//! stays within the 400-line shape.

use super::band_read::{self, Slot};
use super::reach_points::reach_cut;
use super::rest::Rest;
use super::sample_batch::{MoveHits, band_column};
use super::solid_cap::SolidCap;
use super::types::{VerifyContext, Warning};
use super::upright::is_upright;
use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::Point2;

/// Emit shank findings for the sample hits. An open slot can still be
/// stock when the overhang backstop sees hidden material in the annulus.
#[allow(clippy::too_many_arguments)]
pub(super) fn close_moves(
    path: &Toolpath,
    cx: &VerifyContext,
    rest: &Rest,
    groups: &[Vec<(f64, f64, f64)>; 2],
    r: f64,
    kerf_tol: f64,
    grow: f64,
    acquit_ceiling: Option<f64>,
    points: &[Vec<(Point2, f64)>],
    hits: &[MoveHits],
    warns: &mut Vec<Warning>,
    shanked: &mut Vec<usize>,
    shanked_part: &mut Vec<usize>,
) {
    let cap = SolidCap::of(cx.cap_solids, cx.model_excess);
    // #6433: the lowest start of a band wider than the tool.
    let min_above = groups
        .iter()
        .flatten()
        .filter(|b| b.2 > 0.0 && b.1 > r)
        .map(|b| b.0)
        .fold(f64::INFINITY, f64::min);
    for (i, m) in path.moves.iter().enumerate() {
        if m.kind == MoveKind::Rapid {
            continue;
        }
        let pts = &points[i];
        let lean = m.axis.filter(|a| !is_upright(a));
        // #6433: an upright move whose wider bands all stay at or above the
        // prior ceiling. A leaning move is never acquitted.
        let acquitted_by_prior = lean.is_none()
            && acquit_ceiling.is_some_and(|ceil| {
                min_above.is_finite()
                    && pts
                        .iter()
                        .all(|&(_, z)| z.is_finite() && z + min_above >= ceil)
            });
        let mut reported: Option<bool> = None;
        let mut enclosure: Option<(bool, f64)> = None;
        for (bands, band_hits) in groups.iter().zip(hits[i].groups.iter()) {
            let mut convicted = Slot::Open;
            for (&(above, band_r, band_len), &band_hit) in bands.iter().zip(band_hits) {
                if convicted.is_part() {
                    break;
                }
                let Some(col) = band_column(lean, above, band_r, band_len, r) else {
                    continue;
                };
                let mut hit = band_hit;
                // The overhang backstop adds a stock conviction only where
                // no sample of any plane hit. Skip it only when
                // `acquit_reach_by_prior` will unconditionally acquit this
                // whole move against the same prior grid (#6433).
                if matches!(hit, Slot::Open)
                    && !acquitted_by_prior
                    && pts.iter().any(|&(p, z)| {
                        let (upto, partial) = reach_cut(m, i, p, z);
                        let (pc, h0) = (
                            Point2::new(p.x + col.offx, p.y + col.offy),
                            z + col.lo - col.dip,
                        );
                        h0 < cx.stock_top_z
                            && rest.hidden_in_annulus(
                                pc,
                                p,
                                r + kerf_tol,
                                col.r_band + grow,
                                h0,
                                (upto, partial.as_ref().map(|c| &c[..])),
                            )
                    })
                {
                    hit = Slot::Stock;
                }
                // #4816: the corner cap convicted this band. Drop the
                // stock hit only when the one guard proves the band's
                // column stands above every solid. Any doubt keeps the hit.
                if matches!(hit, Slot::Stock)
                    && cap.as_ref().is_some_and(|c| c.clears(pts, &col, grow))
                {
                    hit = Slot::Open;
                }
                convicted = band_read::prefer(convicted, hit);
            }
            match convicted {
                Slot::Open => {}
                Slot::Part | Slot::Stock => {
                    let part = convicted.is_part();
                    shanked.push(i);
                    if part {
                        shanked_part.push(i);
                    }
                    enclosure = None;
                    if reported != Some(part) {
                        reported = Some(part);
                        warns.push(Warning::ShankHit { at: i, part, point: None, short_mm: 0.0 });
                    }
                }
                Slot::Enclosure { part, over_mm } => {
                    enclosure = Some(match enclosure {
                        Some((was, slack)) => (was || part, slack.max(over_mm)),
                        None => (part, over_mm),
                    });
                }
            }
        }
        if reported.is_none()
            && let Some((part, over_mm)) = enclosure
        {
            warns.push(Warning::ShankEnclosure {
                at: i,
                part,
                over_mm,
            });
        }
    }
}
