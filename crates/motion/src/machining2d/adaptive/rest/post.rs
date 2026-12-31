//! The moves of a rest Adaptive plan (issue 2031): per cut depth, per
//! chain - a rapid on a travel plane to the proved-clear position, a
//! plunge down the proved-clear column, the chain's feeds, a rapid
//! straight up. Provenance: RS-274 / ISO 6983 motion vocabulary (G0
//! positioning on a clearance or retract plane, G1 for everything
//! below it); the planes are the pocket ladder's own (`levels`). Ours.
//!
//! Prime Directive: no rapid ends or runs below the top of the cut
//! except straight up out of where the tool has just cut; the chords
//! are posted exactly as they were measured (no arc is fitted over
//! them, so the posted path is the path that was read).

use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::geo2d::Region;
use crate::geometry::Point3;
use crate::machining2d::pocket::PocketParams;

use super::peel::LevelPlan;
use super::stock::RestStock;

/// Note prefix emitted when rest Adaptive holds back material that no
/// pass can cut within the optimal load (#3696).
pub const REST_HELD_BACK_NOTE_PREFIX: &str = "rest Adaptive leaves ";

pub(super) fn post(p: &PocketParams, levels: &[(f64, usize)], plans: &[(Region, LevelPlan)], stock: &RestStock) -> Toolpath {
    let clearance = p.clearance_z;
    let hop = p.retract_z.unwrap_or(clearance).min(clearance);
    let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, clearance));
    b.note(format!(
        "rest Adaptive is planned on the remaining stock of the earlier operations, proved down to Z{:.3} ({} floor(s)); it plunges only where that stock proves the cutter's footprint clear",
        stock.deepest(),
        stock.floors().len()
    ));
    let mut said: Vec<usize> = Vec::new();
    for &(z, at) in levels {
        let Some((_, plan)) = plans.get(at) else { continue };
        if !said.contains(&at) && !plan.chains.is_empty() {
            said.push(at);
            b.note(format!(
                "rest Adaptive from Z{z:.3}: {:.1} mm2 of rest material in {} passes, worst planned load {:.1}% of D against {:.1}%; {:.0} mm in cut, {:.0} mm out of cut, {} retract hops",
                plan.area,
                plan.passes,
                plan.worst * 100.0,
                p.optimal_load * 100.0,
                plan.cut,
                plan.air,
                plan.hops
            ));
        }
        if let Some((mm2, at)) = plan.held_back {
            b.note_once(&format!(
                "{REST_HELD_BACK_NOTE_PREFIX}{mm2:.2} mm2 of rest material where no pass holds the optimal load (near ({:.2}, {:.2})): a finishing pass takes it",
                at.x, at.y
            ));
        }
        for (ci, chain) in plan.chains.iter().enumerate() {
            let Some((e, rest)) = chain.split_first() else { continue };
            // A depth is reached over the clearance plane, a chain of
            // the same depth over the retract plane.
            let cur = b.at();
            let travel = cur.z.max(if ci == 0 { clearance } else { hop });
            b.push(MoveKind::Rapid, Point3::new(cur.x, cur.y, travel), None);
            b.push(MoveKind::Rapid, Point3::new(e.x, e.y, travel), None);
            let above = (p.top_z + p.links.approach.plunge_height.max(0.0)).min(travel).max(z);
            b.push(MoveKind::Rapid, Point3::new(e.x, e.y, above), None);
            b.push(MoveKind::Plunge, Point3::new(e.x, e.y, z), Some(p.plunge_feed));
            for q in rest {
                b.push(MoveKind::Feed, Point3::new(q.x, q.y, z), Some(p.feed));
            }
        }
    }
    let cur = b.at();
    b.push(MoveKind::Rapid, Point3::new(cur.x, cur.y, clearance), None);
    b.finish()
}

/// Extract `(move_index, area_mm2)` when `path` carries a held-back rest
/// material note (#3696), locating the feed move nearest the noted XY
/// spot (falling back to the first non-rapid move, or 0).
#[must_use]
pub fn rest_held_back_move(path: &Toolpath) -> Option<(usize, f64)> {
    for note in &path.notes {
        let Some(rest) = note.strip_prefix(REST_HELD_BACK_NOTE_PREFIX) else { continue };
        let Some((area_str, tail)) = rest.split_once(" mm2 of rest material") else { continue };
        let Ok(area_mm2) = area_str.trim().parse::<f64>() else { continue };
        if !area_mm2.is_finite() {
            continue;
        }
        let xy = tail.split_once("(near (").and_then(|(_, after)| {
            let inner = after.split_once("))")?.0;
            let (xs, ys) = inner.split_once(',')?;
            let x = xs.trim().parse::<f64>().ok()?;
            let y = ys.trim().parse::<f64>().ok()?;
            (x.is_finite() && y.is_finite()).then_some((x, y))
        });
        let at = xy
            .and_then(|(qx, qy)| nearest_feed_xy(path, qx, qy))
            .or_else(|| path.moves.iter().position(|m| m.kind != MoveKind::Rapid))
            .unwrap_or(0);
        return Some((at, area_mm2));
    }
    None
}

fn nearest_feed_xy(path: &Toolpath, qx: f64, qy: f64) -> Option<usize> {
    let q = Point3::new(qx, qy, 0.0);
    let mut best: Option<(usize, f64)> = None;
    for (i, m) in path.moves.iter().enumerate() {
        if m.kind != MoveKind::Feed {
            continue;
        }
        let d = crate::machining2d::adaptive_troch_check::seg_dist(q, m.from, m.to);
        if d.is_finite() && best.is_none_or(|(_, bd)| d < bd) {
            best = Some((i, d));
        }
    }
    best.map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rest_held_back_move_parses_note_and_locates_nearest_feed() {
        let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, 5.0));
        b.push(MoveKind::Plunge, Point3::new(0.0, 0.0, -2.0), Some(100.0));
        b.push(MoveKind::Feed, Point3::new(10.0, 0.0, -2.0), Some(400.0));
        b.push(MoveKind::Feed, Point3::new(29.0, 19.5, -2.0), Some(400.0));
        b.note_once(&format!(
            "{REST_HELD_BACK_NOTE_PREFIX}1.25 mm2 of rest material where no pass holds the optimal load (near (29.10, 19.40)): a finishing pass takes it"
        ));
        let path = b.finish();
        let (at, area) = rest_held_back_move(&path).expect("held-back move");
        assert_eq!(area, 1.25);
        assert_eq!(path.moves[at].kind, MoveKind::Feed);
        assert_eq!(path.moves[at].to, Point3::new(29.0, 19.5, -2.0));
        assert_eq!(rest_held_back_move(&Toolpath::default()), None);
    }

    #[test]
    fn rest_held_back_move_measures_distance_to_segment_not_endpoint() {
        let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, 5.0));
        b.push(MoveKind::Plunge, Point3::new(0.0, 0.0, -2.0), Some(100.0));
        b.push(MoveKind::Feed, Point3::new(100.0, 0.0, -2.0), Some(400.0));
        b.push(MoveKind::Feed, Point3::new(50.0, 5.0, -2.0), Some(400.0));
        b.note_once(&format!(
            "{REST_HELD_BACK_NOTE_PREFIX}0.50 mm2 of rest material where no pass holds the optimal load (near (50.00, 1.00)): a finishing pass takes it"
        ));
        let path = b.finish();
        let (at, _) = rest_held_back_move(&path).expect("held-back move");
        assert_eq!(path.moves[at].kind, MoveKind::Feed);
        assert_eq!(path.moves[at].to, Point3::new(100.0, 0.0, -2.0));
    }
}
